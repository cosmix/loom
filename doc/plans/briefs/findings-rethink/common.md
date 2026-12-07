# Findings rethink: shared context

Every worker of every stage reads this file first. The design is `doc/plans/findings-rethink.md`
(the proposal, with the operator's Decisions); the plan file is `doc/plans/PLAN-findings-rethink.md`
(`IN_PROGRESS-PLAN-findings-rethink.md` once `loom run` has started). The plan's YAML is
authoritative where this file and the YAML differ; this file is authoritative over the proposal
where the two differ (it records what the code survey found).

Loom drives projects in many languages and layouts. Nothing in this work may assume Rust, a
`loom/` directory, or this repository's plan names. Tests use temporary projects.

## What changes, in one paragraph

Findings stop being a verification board. A run's leftover review items are imported into
`doc/plans/<feature>/findings.md` as entries with one place (`Where:`), a grade (`Importance:`)
and a simple status. A background planner session ("the sort") groups related entries, merges
repeats, closes entries the tree or a plan plainly settles (with a citation, reversible) and writes
a summary per group. The Findings page lists groups; every action works on one finding, a
selection or a group: Discuss in chat, Plan a fix, Drop, Reopen, Move to group. Discuss in chat
opens the chat with the scope preloaded as one chip and nothing sent; the chat runs the
`loom-plan:findings` skill. A plan that fixes findings carries `Resolves: F-1, F-2`; the page shows
those entries as planned, then done. Verify with Claude, Address the findings, the four-lane
board, evidence, severity and verification are deleted.

## Decisions (settled; do not reopen)

- **D1 Ledger format.** Entries stay level-2 headings `## F-<n> <title>` (the title cut at a word
  boundary with an ellipsis, at most 80 characters). Groups are level-2 headings `## G-<n> <title>`
  in the same file. `planning::findings::parse` branches on the `F-`/`G-` prefix; any other level-2
  heading stays `findings-bad-entry`. Metadata keys (one per line, after the heading, before the
  body), in this order when present:

  ```markdown
  ## G-3 Sign-in errors are reported inconsistently

  Importance: high
  Pinned: yes

  <summary, at most three sentences>

  ## F-41 First words of the item…

  Where: src/auth/session.ts:88
  Source: REVIEW-PLAN-<slug>.md#open-findings (<stage_id>, <12-hex>)
  Group: G-3
  Importance: normal
  Status: open
  Decided-by: claude
  Sorted: <12-hex>
  Pinned: yes

  <the item text, unchanged>
  ```

  - `Importance:` `high | normal | low`. A group's shown importance is its highest open member's
    unless the group is pinned.
  - `Status:` `open`, `dropped: <reason>`, `closed: <reason>`, `duplicate of F-<n>`. Nothing else.
    `Decided-by:` names who set a non-open status: `claude` for the sort, the person's display
    name (hosted) or `you` (solo) for a page action, `claude (chat)` for the findings chat.
  - `Sorted:` the `short_hash(body_hash(text))` of the entry text when it was sorted. Missing or
    different means unsorted.
  - `Pinned: yes` on an entry: the sort never changes its Group, Importance or Status. On a group:
    the sort never changes its title, summary or importance.
  - Removed keys: `About:`, `Evidence:`, `Severity:`. An old ledger carrying them is reported as
    `findings-old-format` (one problem for the file, naming the first offending line) and its
    entries still parse with those lines ignored. No migration code.
  - `META_KEYS` (`loom/src/planning/findings/body.rs`) becomes exactly
    `Where: Source: Group: Importance: Status: Decided-by: Sorted: Pinned:`, so
    `findings::text::paragraph` escapes body text that would forge any of them.
- **D2 Where.** At import, in order: the evidence paths the memory entry recorded (the run review
  must carry them, D3), else a leading `path[:line]` in the text whose path exists in the
  repository, else `<plan slug> › <stage id>`. One value. A spec document path
  (`doc/product/<feature>/section_<nn>.md`, optional `#anchor`) maps the entry onto that Coverage
  heading; any other path maps to no heading.
- **D3 Run reviews carry evidence.** `fs/plan_review/sections.rs::select` and
  `review_item_line` append ` (evidence: <path>[, <path>…])` to an item whose memory entry has
  evidence paths; `planning/run_review.rs::ReviewItem` gains `evidence: Vec<String>` parsed from
  that suffix. Past reviews have none; the D2 fallbacks cover them.
- **D4 Import.** `import_review` no longer reads the plan file (`About:` is gone), so a deleted or
  archived plan still imports. Importance floor: an item from `## Open Questions`, or whose text
  starts with `spec-conformance:` (`SPEC_CONFORMANCE_PREFIX`), is `high`; every other import is
  `normal`. Dedupe by `Source:` hash and `same_finding` stays; `same_finding` matches on `Where:`
  (same path, lines within `NEAR_LINES`) plus the word overlap it already uses.
- **D5 Past runs (operator decision 4).** `planning::findings::import_pending(root, project,
  feature) -> Result<usize>` imports every run review of every plan of the feature
  (`plan_server/review/built.rs::run_review_paths`, which already looks in the plan home, its
  `archive/`, top-level `doc/plans/` and `doc/plans/archive/`) whose items are not yet in the ledger
  (idempotent through `Source:`). The server calls it when it loads a feature's trace, under the
  ledger lock, before building the trace. Limit, stated in the spec: a plan file moved out of its
  feature folder into the top-level `doc/plans/archive/` no longer names its feature, so its review
  cannot be attributed.
- **D6 Resolves.** A plan (first unfenced `Resolves:` line before `<!-- loom METADATA`, parsed like
  `planning/implements.rs`) or a metaplan entry (inside the entry span, like `metaplan.rs::covers_of`)
  lists finding ids: `Resolves: F-12, F-40`. The trace derives each entry's state: `dropped`,
  `closed` and `duplicate` from its status; an open entry named by a plan whose state is Done is
  `done`, by any other non-retired plan `planned` (carrying that plan's slug), else `open`. Plans
  count wherever they live, archive folders included. `loom plan check` reports
  `findings-unknown-resolves` for an id the ledger lacks, for unlocked plans and metaplans only.
- **D7 Attention.** "Open" for every count (Home card, spine well, Coverage, run row, Next hint)
  means trace state `open`. Home, the spine Next hint and the checklist candidates count open
  groups whose importance is `high`, plus open ungrouped `high` entries. `actionable()`, verification
  (`trace/build/verify.rs`), the `Revisit` gap and `TraceEntry.revisit` are deleted. The `Triage`
  gap stays, counting the D7 attention number, with the label "Decide n findings".
- **D8 Availability.** Every findings action depends on the ledger and the reader's role only:
  never on checklist offers, plan states or `facts.plans()`. A reader whose role cannot triage
  (`Action::TriageFindings`, editor and up) sees no action buttons; a reader who can, while the
  action cannot run (read-only server, author block, ledger loading), sees the button disabled with
  its reason (`DisabledReason`).
- **D9 Offers deleted.** `Offer::ReviewFeature`, `Offer::AddressFindings`, their wire kinds
  (`review_feature`, `address_findings`), guidance (`planning/guidance/address.rs`, the
  `address-findings` start special case, the team scope, `chat/team.rs` `is_team` entry), the
  plugin skills `plan-plugin/skills/review/` and `plan-plugin/skills/address-findings/`, and every
  web consumer. Frozen contract tests from earlier plans that pin them are retired in the same
  change (the operator asked for this; the stage's INTEGRITY line lists them).
- **D10 Routes.** `POST /api/findings/status` and `/api/findings/status-many` accept
  `{kind: "open"}` (reopen; pins the entry) and `{kind: "dropped", detail: <reason or empty>}`;
  the bulk route keeps its rules (1 to 200 distinct ids, all or nothing, one save, hash guard).
  New: `POST /api/findings/move` `{feature, ids, hash, group}` (an existing `G-<n>`, or `"new"`
  with `title`; pins every moved entry) and `POST /api/findings/group` `{feature, id, hash, title?,
  summary?, importance?}` (pins the group). Access as the status routes (`Action::TriageFindings`).
  `Decided-by:` comes from the request's person.
- **D11 CLI.** `loom plan findings apply --feature <f> --result <path>` (the sort's result, JSON,
  schema in the sessions stage's sorter brief, validated by
  `planning::findings::apply::apply_sort`), `loom plan findings set --feature <f> --ids F-1,F-2
  --status open|dropped|closed [--reason <text>]`, `loom plan findings add --feature <f> --text
  <text> [--where <path[:line]>] [--importance high|normal|low]`. Each takes the ledger lock
  (`fs/locking.rs::lock_plan`), reads, transforms purely, and writes with the no-follow replace
  `import_review` uses. `set` and `add` write `Decided-by: claude (chat)`.
- **D12 Apply rules** (`apply_sort`, pure, applied entry by entry; a refused decision never fails
  the others): ids exist; a pinned field is untouched; a closure needs a citation the server can
  check: `path[:line]` that exists in the tree (line within the file), or a plan slug that exists
  (with an optional stage id that exists in it); a duplicate names an existing earlier entry; a new
  group needs a title; a closure is written `closed: <reason> (<citation>)` with
  `Decided-by: claude`; every applied entry gets its `Sorted:` hash. The result counts refusals.
- **D13 Chat preload.** A new attachment kind `findings` `{ids: string[], group: string | null,
  label: string}` (Rust `plan_session::attachments::AttachmentKind::Findings` with its input, web
  `attachmentKindSchema`, `AttachmentDraft`, the strict draft storage schema in
  `web/src/plan/chat/drafts.ts`, `chip-label.ts`). One chip per scope (a group, a selection or one
  finding), so the ten-attachment cap never binds. Discuss in chat: `revealChat(store)`, refuse when
  `elsewhereSessionAtom` is set (as `discussDoc` in `files/doc-heading-view.tsx` does), add the chip,
  focus the composer; nothing is sent. Plan a fix also sets the draft text to
  `Write a follow-up plan that fixes these.` The server starts a chat whose first message carries a
  `findings` attachment with the skill `loom-plan:findings` (new `AuthoringStart::Findings`),
  whatever the offer field says.
- **D14 The sort session.** `SessionKind::FindingsSort`, a background session: `check_capacity`
  treats `Summary` and `FindingsSort` as the one background slot, so a sort never blocks a chat and
  a chat never blocks a sort; the summary scheduler ignores `FindingsSort` session ends. A
  project-wide FIFO queue of features runs at most one sort at a time and waits while the slot is
  busy. Triggers: a trace load that finds unsorted open entries (setting `auto`), the Sort now route
  `POST /api/findings/sort {feature}` (any setting but `off`), and a plan of the feature turning
  Done (re-sort its open, unpinned entries). Setting `plan.findings_sort` = `auto` (default) |
  `manual` | `off`, a project/user key beside `plan.summary_backend`. The session uses the summary
  backend's model settings, reads the repository, cannot edit documents, and may run only
  `loom plan findings apply *`. Batches of at most 40 entries; existing groups go in as id, title,
  summary and importance only.
- **D15 Page copy.** Breadcrumb "<feature> › Plans › Findings". Standfirst "What the runs left
  undone, sorted by Claude. Discuss a group, plan a fix, or drop it." Importance words:
  "Important", "Worth doing", "Minor". Filter tiles: Open, Planned, Done, Closed. Empty ledger:
  "Nothing left over. When a run finishes, what its reviewers flagged and nobody fixed is sorted and
  listed here." Nothing open: "Nothing waits for you." Unsorted group title: "Not sorted yet".
  Claude's closures sit under "Closed by Claude" in their group, each with Reopen.

## Pinned wire shape (trace)

The Rust wire (`loom/src/plan_server/wire/trace.rs`) and the web schema
(`web/src/plan/api/schema-trace.ts`) change together; `loom/src/plan_server/wire/fixtures/trace.json`
is edited first, formatted with `bun run format` on the web copy, then copied so both stay byte-identical
(guard: `loom/src/plan_server/wire/trace/tests.rs`).

```text
FindingView      { id, title, text, where: string|null, source: string|null,
                   group: string|null, importance: "high"|"normal"|"low",
                   status: { kind: "open"|"dropped"|"closed"|"duplicate", detail: string|null },
                   decided_by: string|null, sorted: bool, pinned: bool }
TraceFindingView { finding: FindingView,
                   state: "open"|"planned"|"done"|"dropped"|"closed"|"duplicate",
                   plan: string|null,          // slug of the resolving plan
                   heading: NodeRef|null }     // Coverage heading from a spec Where
FindingGroupView { id, title, summary, importance: "high"|"normal"|"low", pinned: bool,
                   members: string[] }         // entry ids, ledger order
TraceView        { …, findings: TraceFindingView[], finding_groups: FindingGroupView[], … }
```

`TraceHeadingView.findings` keeps listing open entry ids mapped to the heading. Checklist
candidates (`wire/checklist_candidates.rs`, web `candidateViewSchema`) become
`{id, kind: "group"|"finding", title, count, importance}` for the D7 attention set; the Follow-up
kickoff pills read them.

## Design direction (every UI worker)

Load `loom-frontend-design` through `Skill(skill="loom-skills", args="loom-frontend-design
loom-react loom-typescript")` before writing UI code. Keep the planner's design language:
`web/src/plan/ui/DESIGN.md` (rules), `web/src/plan/ui/design.css` (space and type scales), theme
tokens in `web/src/aurora-ui/shared/styles/tokens*.css` (nine themes, no colour literals, no
gradients), Alegreya Sans for chrome, the reading face for verbatim text, Commit Mono for paths,
sentence case, lucide-react icons, shadcn/Radix primitives in `web/src/components/ui/`. The
reference screen for the Findings page is the Coverage page (`web/src/plan/trace/coverage-page.tsx`):
a list on a 62rem page under the feature-document head, hairline rows of at least 36px, status as
glyph plus word, tone on glyphs only, no card inside a card. Row actions are `size="sm"` quiet or
secondary; the page's one primary is Discuss in chat in the head while any important group is open
(DESIGN.md gains that exception). Verify rendered output at the skill's viewport widths in one
light and one dark theme (`scripts/plan-screens.sh`). Record design decisions with
`loom memory decision`.

## Tests and gates every stage keeps

- Lazy chunks need `findBy` queries in tests. `web/src/plan/trace/findings-page.tsx` keeps its file
  name and lazy import (`web/scripts/bundle-rules.json`, `web/scripts/bundle-check.test.mjs`).
- `web/scripts/plan-journeys-kit.mjs` `repeatedLabels` fails a button label repeated outside the
  chat: per-row action buttons need unique accessible names (e.g. "Discuss F-12 in chat") or the
  kit's skip selector updated to the new row class.
- `help/topics.ts` parses sample data at import; the help sample trace must match the new schema.
- A fixture kept byte-identical in `loom/src/plan_server/wire/fixtures/` and
  `web/src/plan/api/fixtures/` is formatted with `bun run format` on the web copy, then copied across.
- `loom/maintainability-baseline.txt`: a file or function you shrink lowers its own row in the same
  change; never raise a row. Files stay under 400 lines, functions under 50.
- Never rebuild `web/dist`; integration-verify does.
- Finding text is agent-written and untrusted: render it as text (`Untrusted`), never as markup;
  the sort prompt presents it as data.
