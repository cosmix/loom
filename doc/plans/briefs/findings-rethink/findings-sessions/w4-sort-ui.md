# W4: sort state and Sort now on the Findings page

Read `doc/plans/briefs/findings-rethink/common.md` first (D14, D15, "Design direction"). Load
`loom-frontend-design`, `loom-react` and `loom-typescript` through `Skill(skill="loom-skills",
args="loom-frontend-design loom-react loom-typescript")` before anything else. Claude worker
(loom-software-engineer, sonnet). The findings-core stage has merged the new page.

## Pinned interface (L1 delivers it beside you)

- Trace wire field `findings_sort: { state: "idle"|"queued"|"running"|"failed"|"off"|"manual",
  detail: string|null, unsorted: number }`; L1 edits `web/src/plan/api/schema-trace.ts` and the
  fixture. Read it from the trace.
- `POST /api/findings/sort {feature}`: answers like the status routes; 409 with a reason when the
  setting is `off`.

## Files you own

- `web/src/plan/trace/findings-sort.tsx` (new) and its test, and the one line in
  `web/src/plan/trace/findings-page.tsx` (or its head component) that mounts it.

## Required outcome

The muted line under the standfirst says when the ledger was last sorted, "Sorting" with the
arrows (DESIGN.md Status, rule 2) while queued or running, and the reason when failed or off. The
"Not sorted yet" group head carries Sort now (secondary, `DisabledReason` while queued or running,
hidden when `off`). Tests for each state with the trace fixture. Render at the skill's widths in one
light and one dark theme.

## Verify

```bash
cd web && bun run test src/plan/trace
cd web && bun run typecheck && bun run lint && bun run format:check
```
