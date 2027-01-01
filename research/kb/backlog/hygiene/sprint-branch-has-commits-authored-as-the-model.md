---
type: Backlog Item
title: "The FxFx sprint branch carries commits authored 'Claude'"
description: "One cloud session's 23 commits on claude/keen-lovelace-k3ytoj are authored Claude <noreply@anthropic.com>; a squash merge would add a model co-author, which AGENTS.md forbids."
area: hygiene
state: needs-user
priority: high
closes_when: "The commits are re-authored to the owner (a history rewrite and force-push of the sprint branch, which needs the owner to say so), or the pull request is merged in a way that adds no co-author line."
blocked_by: []
opened: 2027-01-01
tags: [attribution, git]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: k4, resource: "../../sprints/fxfx-drell-yan/sessions/K4-report.md", title: "fxfx-drell-yan K4 report"}
---
One cloud session's container refused the git identity setup, so its commits (23, merged into claude/keen-lovelace-k3ytoj) are authored Claude <noreply@anthropic.com>. A squash merge would add a model co-author, which AGENTS.md forbids.

The session is K4 ([K4](../../sprints/fxfx-drell-yan/sessions/K4-report.md)); its messages are clean (the `Assisted-by` trailer,
no co-author line), only the author field is wrong. Every other session's commits
are authored by the owner. The manager did not rewrite pushed history on its own
authority.
