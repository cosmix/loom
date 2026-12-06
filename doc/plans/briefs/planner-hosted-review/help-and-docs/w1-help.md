# W1: Help for hosted planners, and the topics the other stages changed

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decision D15; D4 to D14 say what
changed). Load `loom-frontend-design`, `loom-react` and `loom-typescript` through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")` before
anything else.

This stage runs after the four implementation stages merged: describe the merged UI as it is. Open
each screen you describe (read its component) before writing about it; never write help from
`common.md` alone. `loom memory show --all` lists the design decisions the earlier stages recorded.

## Files you own

- `web/src/plan/help/**` except the new frozen contract `web/src/plan/help/hosted-help.contracts.test.tsx`

## Where things are

- `help-dialog.tsx` (search, topic nav, `TopicDetail`), `help-dialog-nav.tsx`,
  `help-dialog-footer.tsx`, `help-search.ts`, `topics.ts` (9 topics, inline TS, `topics.ts:35-169`),
  `shortcuts.tsx`, `legend*.tsx`, scene files (`chat-scene.tsx`, `features-scene.tsx`,
  `reading-scene.tsx`, `pressure-scene.tsx`, `getting-around-scene.tsx`, `pinned-scene.tsx`),
  `sample.ts` (a solo `SAMPLE_SERVER`).
- `topics.ts` parses sample sessions at import: a new required `SessionView` key breaks every suite
  that imports the help footer.
- `topics.test.tsx` pins the topic id and label list (`:40-49`), the count 9 (`:51`), the
  getting-around scene count and note count.

## Required outcome (D15)

1. A new topic "Working together" (id `together`), placed after "Chat and sessions", for planners
   shared with others: nicknames and how others see you; people, colours and the person card (Go
   to, Follow, Mention in chat); shared pointers and their two switches; following someone,
   including across features; shared chats, "to Claude" and `@claude`; attaching files from your
   computer and project documents; comments and `@name`; Request review and answering one; the
   inbox and what lands there; version history; roles (viewer, commenter, editor, owner; open
   planners make everyone an owner); the web fetch policy chosen by whoever runs the planner. Each
   note is one or two short sentences. A scene is welcome where it helps; a hosted sample must not
   change `SessionView`.
2. "Chat and sessions": add rooms (shared chats) and attachments; keep the solo content.
3. "Findings": the To-verify lane, Verify with Claude, selecting and dismissing several at once,
   opening the passage.
4. "Getting around": the redesigned Home (invitation band first, Unfinished, features, Standalone
   plans) and Settings › Web fetches (five modes, the operator commands in hosted mode).
5. Search finds the new topic by "hosted", "nickname", "follow", "pointer", "inbox", "review",
   "share" (`help-search.ts`).
6. Update `topics.test.tsx` for 10 topics and the changed notes (expected edits: the operator asked
   for this content), keeping every structural assertion that still holds.

## Verify

```bash
cd web && node_modules/.bin/vitest run src/plan/help
cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check
```

Render the help dialog on the new topic at the skill's widths in a light and a dark theme. Report
what changed.
