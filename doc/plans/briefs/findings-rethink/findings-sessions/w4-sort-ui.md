# W4: sort state and Sort now on the Findings page

Read `doc/plans/briefs/findings-rethink/common.md` first (D14, D15, "Design direction"). Load
`loom-frontend-design`, `loom-react` and `loom-typescript` through `Skill(skill="loom-skills",
args="loom-frontend-design loom-react loom-typescript")` before anything else. Claude worker
(loom-software-engineer, sonnet). The findings-core stage has merged the new page.

## Pinned interface (L1 delivers it beside you)

- Trace wire field `findings_sort: { state: "idle"|"queued"|"running"|"failed"|"off"|"manual",
  detail: string|null, unsorted: number }`; L1 edits `web/src/plan/api/schema-trace.ts`, the
  fixture and `web/src/plan/help/sample-trace.ts`. Read it from the trace. Until L1's schema
  lands, write against this shape and run your tests once L1 reports the schema done.
- `POST /api/findings/sort {feature}`: answers like the status routes; 409 with a reason when the
  setting is `off`. Post through the page's existing findings request helper (the one Drop and
  Move use), so errors render the same way.

## Files you own

- `web/src/plan/trace/findings-sort.tsx` (new) and its test, and the one line in
  `web/src/plan/trace/findings-page.tsx` (or its head component) that mounts it.

Read-only, frozen at the contract phase: `web/src/plan/trace/findings-sort.contracts.test.tsx`.

## Required outcome

The muted line under the standfirst says "<n> not sorted yet" while idle with unsorted entries
(nothing when `unsorted` is 0; the wire carries no time of the last sort, so the line never shows
one), "Sorting" with the arrows (DESIGN.md Status, rule 2) while queued or running, the reason
when failed, and when `off` a line naming the setting ("Sorting is off in settings"). The "Not sorted yet" group head carries
Sort now (secondary, `DisabledReason` while queued or running, hidden when `off`); clicking it
posts once and never twice on a double click. A reader who cannot triage findings sees the line
and no button. Tests for each state with a clone of the trace fixture whose `findings_sort` the
test sets. One test mounts the page once and pushes `trace_changed` socket messages (as
`web/src/plan/trace/state.ts` handles them) while the mocked trace GET answers queued, then
running, then failed, with the ledger untouched: the line follows each state without a remount
(the queue broadcasts `TraceChanged` on every phase change, common.md D14). Stage-time checks are
jsdom tests only; integration-verify renders the page at the
skill's widths in one light and one dark theme.

## Verify

```bash
cd web && bun run test src/plan/trace
cd web && bun run typecheck && bun run lint && bun run format:check
```
