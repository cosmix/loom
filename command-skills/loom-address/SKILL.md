---
name: loom-address
description: Folds the pressure-test reviews of a loom plan into it. Use only when the user asks to address a plan review; the argument is the plan path.
---

The argument is the plan file path; treat it as <PLAN>. If it is missing, ask for it and stop.

Read the reviews of the plan. They are codex-<basename of <PLAN>> and agy-<basename of <PLAN>> in the SAME directory as the plan (for example, when <PLAN> is doc/plans/PLAN-foo.md the reviews are doc/plans/codex-PLAN-foo.md and doc/plans/agy-PLAN-foo.md). Read whichever of the two exist, and read <PLAN> alongside them.

⚠️ IF NEITHER REVIEW FILE EXISTS, STOP. It means the reviewers failed to produce one. An empty review file counts as missing. Reply saying exactly that and change NOTHING — not the plan, not planning-omissions.md. Do NOT substitute a review of your own: this skill's only job is to fold in someone else's findings, and an unreviewed edit pass on the plan is worse than no pass at all.

Work through each point in each review. Validate each point against the ACTUAL code and the sibling plans BEFORE accepting it — reviews are sometimes written against a stale draft (line references drift; a point may already be folded in) and are sometimes wrong. If a point is valid, fix the plan to address it. If a point is not valid or already addressed, explain why in your reply — not in the plan.

When an accepted fix touches a contract another plan provides or consumes (symbol names, signatures, file ownership, seams), fold the fix in AND state the required sibling-plan amendment explicitly in the plan as a blocking note — never silently diverge from a sibling.

After folding all fixes, run two closing sweeps: (1) self-consistency — rg each changed claim across the whole plan file and reconcile prose ⇄ YAML (a half-applied correction is worse than none); (2) coverage — every capability the updated prose promises must appear in a stage's artifacts:/wiring:/acceptance; a fix that lands only in prose is invisible to loom's gates.

⚠️ THE PLAN MUST STAY SELF-CONTAINED: fold every accepted fix directly into the plan file, because the executor reads only the plan. Do not move required detail into external notes.

Record any omissions, mistakes, or bad assumptions this review surfaced about the original plan in planning-omissions.md at the root of the repo. If the file is still there, append to it.

Never edit the plan's `## Pressure tests` section: `loom pressure` writes that record.
