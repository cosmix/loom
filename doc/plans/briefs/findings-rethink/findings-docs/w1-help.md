# W1: Help for the new Findings page

Read `doc/plans/briefs/findings-rethink/common.md` first. Load `loom-frontend-design`,
`loom-react` and `loom-typescript` through `Skill(skill="loom-skills", args="loom-frontend-design
loom-react loom-typescript")` before anything else. Claude worker (loom-software-engineer, sonnet).
This stage runs after the implementation merged: open each screen you describe (read its
component) before writing about it; `loom memory show --all` lists the design decisions the earlier
stages recorded.

## Files you own

- `web/src/plan/help/**` except the new frozen contract `web/src/plan/help/findings-help.contracts.test.tsx`

## Required outcome

1. The Findings topic (`help/maps-help.tsx` `FindingsHelp`, `FINDINGS_TIPS`, `help/topics.ts`
   entry and description, the specimen, the legend entries for the spine well, the sample trace)
   describes the merged page: what lands there after a run, that Claude sorts it (groups, repeats,
   closures it can cite, "Closed by Claude" and Reopen), the three scopes, Discuss in chat, Plan a
   fix, Drop, Move to group, planned and done through a plan's `Resolves:` line, and the
   `plan.findings_sort` setting. Each note one or two short sentences.
2. Nothing in help mentions Verify with Claude, Address the findings, Review the feature, evidence,
   severity, To verify or lanes.
3. Search finds the topic by "findings", "sort", "discuss", "follow-up". The help dialog's search
   (`help/help-dialog.tsx` ~64) matches only a topic's `label`, `description` and `intro`, so
   each of those words appears in one of the three for the findings topic; a word only in a note
   or a tip is not found.
4. Update `topics.test.tsx`, `maps-help.test.tsx`, `legend.test.tsx` for the new content (expected
   edits: the operator asked for this redesign), keeping every structural assertion that still holds.

## Verify

```bash
cd web && bun run test src/plan/help
cd web && bun run typecheck && bun run lint && bun run format:check
```

Stage-time checks are jsdom tests (`web/dist` is not rebuilt here); integration-verify renders
the help dialog on the Findings topic at the skill's widths in one light and one dark theme.
`help/topics.ts` parses `help/sample-trace.ts` with `traceViewSchema` at import: keep the sample
trace valid against the merged schema (`findings`, `finding_groups`, `findings_sort`).
