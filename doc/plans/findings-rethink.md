# Findings rethink: proposal

Status: proposal for operator approval. No product code changes until it is approved.
This is a design document; the loom plan is written afterwards with `/loom-plan-writer`.

Loom drives projects in many languages and layouts. Nothing below depends on a project's language,
size or directory names; the argument rests on how the feature behaves for any project.

## 1. What findings are today

### Where they come from

1. During a run, reviewers and stage agents record `loom memory` entries. When the plan completes,
   the run review `REVIEW-PLAN-<slug>.md` gets `## Open Findings`: every suggestion never
   implemented or discarded, and every note or decision deferred
   (`loom/src/fs/plan_review/sections.rs:66-85`), plus `## Open Questions`.
2. Plan completion calls `import_review` (`loom/src/fs/plan_lifecycle.rs:225`, `:241-257`), which
   appends one ledger entry per item to `doc/plans/<feature>/findings.md`
   (`loom/src/planning/findings/import.rs:56`). An imported entry gets:
   - `About:` = the plan stage, then the plan's whole `Implements:` line (`import.rs:129-130`);
   - no `Evidence:`, no `Severity:` (`import.rs:135-136`);
   - `Status: open`.
3. The only other source is the `loom-plan:review` session ("Review the feature"), meant to verify
   imported entries and record what the user saw (`plan-plugin/skills/review/SKILL.md:17-45`).

### What the trace makes of them

- `evidence_check` marks an entry `Unverified` when it has no quote of three or more words, no
  severity, or no About node (`loom/src/planning/trace/build/verify.rs:80-91`). Every imported
  entry is unverified by construction.
- "Actionable" means open and verified (`loom/src/planning/trace/mod.rs:212-214`). Everything
  downstream filters on it.

### What a person sees and can do

- `/f/<feature>/findings`: a board of four lanes, To verify, Yours to decide, Addressed, Set aside
  (`web/src/plan/trace/findings-model.ts:112-127`), eight card states (`:86-101`), a dialog per
  card, checkboxes with a bulk dismiss bar, and two session buttons.
- Counts and marks elsewhere: the Plans page row (`web/src/plan/feature/run-panel.tsx:121-140`),
  the spine instrument and Next hint (`loom/src/planning/trace/build/gaps.rs:52-58`), Home cards
  (`web/src/plan/home/attention.ts:22`), Coverage rows and opened passages
  (`trace/coverage-model.ts:169-174`, `trace/passage-coverage.tsx:61`), Follow-up kickoff pills
  (`web/src/plan/new/kickoff-starters.tsx:86-111`).
- Actions: Dismiss (one or many, with a reason), Reopen, Open the passage (the first About node,
  `findings-sheet.tsx:61`), Verify with Claude (starts the review session,
  `findings-verify.tsx:7-8`), Address the findings (a team session over actionable findings,
  `loom/src/planning/guidance/address.rs:53-57`).
- Verify with Claude exists only while the checklist holds the `review_feature` offer, which needs a
  running or done plan in the feature folder (`loom/src/planning/checklist/offers.rs:330-333`). Once
  completed plans are moved to an archive folder the offer vanishes, the To verify lane shows a grey
  line, and the findings are left with Dismiss as their only action.

### What happens downstream

- Address the findings edits specs and unlocked plans and marks entries `addressed` or
  `unaddressed`. It never touches code.
- Follow-up kickoff offers actionable entries as seeds
  (`loom/src/plan_server/wire/checklist_candidates.rs:56-62`); `loom-plan:metaplan` reads the
  ledger for candidates (`plan-plugin/skills/metaplan/SKILL.md:31-33`).
- Nothing in `loom run` reads `findings.md`; the ledger is read only under `planning/` and
  `plan_server/`. The signal section `## Dependency Findings`
  (`loom/src/orchestrator/signals/generate/findings.rs:1-2`) is unrelated: journal entries of a
  stage's dependencies inside one run.

A finding changes a later run only if a person verifies it, starts a follow-up from it, and the
plan writer carries it into a plan by hand. No link records that this happened.

## 2. Why it is not useful

Each point follows from the code above and holds for any project.

1. **The model does not fit the input.** A finding is modelled as a defect in a spec or plan
   passage, proven by a quote from that passage. The input is whatever a run's reviewers suggested
   and nobody implemented: mostly notes about code, in any language, citing a file and line. A
   quote from a spec section cannot show such a problem. The review skill says to dismiss "a
   code-level note … that no spec or plan change would settle" (`review/SKILL.md:27-29`), so much
   of what is imported exists to be dismissed.
2. **Nothing happens until two manual passes are done.** Imports are unverified by construction,
   and the Home count, the Next hint, the Coverage count, the kickoff pills and the address run
   all filter on actionable. A fresh import fills To verify and leaves every other signal at zero.
3. **The only action can disappear.** Verify with Claude is gated on a plan in the feature folder;
   archiving completed plans removes it while the findings stay.
4. **The loud action aims at the wrong target.** Address the findings edits documents; most
   entries ask for code changes, which only a plan and `loom run` can make.
5. **No grade.** The source has no severity. A question that blocks the spec and a note its author
   called harmless arrive looking the same, in one lane.
6. **No location.** `About:` is the stage plus the plan's whole `Implements:` line, so every
   finding of a plan is "about" the same headings, and "Open the passage" opens the plan's stage
   entry. The file and line a note cites is plain text in a title that older imports cut mid-word.
7. **No reduction.** Related notes arrive as separate cards; a note fixed by a later stage or a
   later plan stays open; only literal repeats are merged. The person is the only filter, one card
   at a time.
8. **Machinery heavier than the content.** Four lanes, eight states, a dialog, a selection bar,
   two sessions and three vocabularies (verify, address, triage). The previous plan (D4,
   `doc/plans/briefs/planner-hosted-review/common.md:53-65`) explained the lanes and made mass
   dismissal cheaper, which empties the board faster and gives it no use.
9. **Names that say nothing.** "Verify with Claude" and "Address the findings" name internal
   states, and neither says what will change.
10. **Nobody is asked.** The ledger changes at run completion, as an uncommitted file
    (`doc/product/feat-planner/section_11.md:411`); nothing tells the author then what the run left
    and what it amounts to.

Illustration only, one project's ledger after three runs: over a hundred open entries, nearly all
code notes, none verified, none ever triaged.

## 3. The job, and the concepts considered

### The job

**Who:** the feature's author or owner, back in the planner after `loom run` finished a plan.

**When:** at run completion, and when starting the next plan of the feature.

**Decision:** "Is this feature finished, or does it need a follow-up plan, and what goes into
it?" The person should decide over a handful of described groups, with the reading, merging and
checking already done, and should be able to hand any part of it to Claude in one press.

### Concepts

- **A. Remove the ledger.** Follow-up kickoff reads the run reviews directly. Cheap; no memory of
  what was planned or dropped, no reduction, no after-run signal.
- **B. A decision list a person works through item by item.** Better than today, but it keeps the
  person as the filter; the cost grows with every run.
- **C. Fold into existing surfaces** (spec open questions, Coverage marks, knowledge files). No
  single answer to "what did the run leave"; machine edits to settled documents.
- **D. Sorted findings (recommended).** Claude pre-processes every import into a few graded,
  summarised groups and closes what the tree or a plan already settles. The person reads groups
  and acts on a finding, a selection or a group; one button opens a conversation with the chosen
  items preloaded, and from it Claude plans a fix, changes the spec or drops them.

D is B with the reading done by Claude and the conversation as the main action. The rest of this
document specifies D.

## 4. The recommendation in detail

### 4.0 Availability rule

Every action on findings depends on the ledger alone: Discuss in chat, Plan a fix, Drop, Reopen,
Move to group, Sort now and the automatic sort are available whenever `findings.md` holds a
matching entry and the reader has the permission. None is a checklist offer, and none reads the
feature's plan list, plan states or step. A feature whose plans are all archived, retired or
deleted keeps every action.

- Discuss in chat and Plan a fix are page actions that start a chat with the `loom-plan:findings`
  skill directly; they do not go through `Offer` (`loom/src/planning/checklist/offers.rs`).
- The sort triggers on ledger content (an unsorted entry). Plan events only add rechecks.
- `Resolves:` and the "covered by a plan" closure read plans wherever they live, the archive
  included; a missing plan makes an entry read open, never hides an action.
- When an action cannot run (read-only server, no session available, no permission) its button
  stays in place, disabled, with the reason (`DisabledReason`). A button is never replaced by a
  line of text.

### 4.1 Model

The ledger stays `doc/plans/<feature>/findings.md`, plain Markdown: a groups part, then entries.

```markdown
# Findings

## Groups

### G-3 Sign-in errors are reported inconsistently

Importance: high
Sorted-by: claude

Four notes say the same failure answers differently depending on the route. Left alone, clients
cannot tell a missing session from a refused one.

## Entries

### F-41 <first words of the item>

Where: <path>:<line>
Source: REVIEW-PLAN-<slug>.md#open-findings (<stage>, <hash>)
Group: G-3
Importance: high
Status: open
Sorted: <hash of the item text>

<the item text, unchanged>
```

- **`Where:`** one place, replacing `About:`: the paths the memory entry recorded as evidence
  (`MemoryEntry.evidence`, `loom/src/fs/memory/types.rs:160-162`; the run review must carry them),
  else a leading `path[:line]` in the text that resolves in the repository, else the plan stage.
  No assumption about language or layout.
- **`Importance:`** `high`, `normal` or `low`, on entries and groups (a group takes its highest
  open member's). Deterministic floors at import: an item from `## Open Questions` or one that
  starts with `spec-conformance:` (`loom/src/orchestrator/signals/generate/product_sections.rs:93-94`)
  is `high`. The sorter grades the rest.
- **`Status:`** stored values: `open`, `dropped: <reason>`, `closed: <reason>`,
  `duplicate of F-<n>`. A status set by the sorter carries a `Decided-by: claude` line; one set by
  a person or a chat names who.
- **Planned and done are derived.** A plan or metaplan entry carries `Resolves: F-12, F-40`. An
  open entry named by a plan not yet done reads *planned*; by a done plan, *done*.
  `loom plan check` reports a `Resolves:` id the ledger does not hold. Plans are found wherever
  they live, archive folders included.
- **`Sorted:`** the hash of the item text at the time it was sorted; an entry without it, or whose
  hash differs, is unsorted.
- **`Pinned:`** set when a person moves, regrades or reopens an entry or edits a group. The sorter
  never changes a pinned field.
- Removed: `Evidence:`, `Severity:`, `About:`, `addressed`, `unaddressed`, `FindingCheck`
  (`Verified`, `Unverified`, `Stale`, `Duplicate`), `actionable()`.
- Attention (Home, spine, Coverage) counts open groups of `high` importance only.

No migration: an old-format ledger is a parse problem the page reports.

### 4.2 Pre-processing: the sort step

**Purpose.** Turn raw imports into a few groups a person can read: related findings together,
repeats merged, findings the tree or a plan already settles closed with a reason, each finding
graded, each group summarised in plain words.

**When it runs.**

| Trigger | Work |
| --- | --- |
| Import added entries (a plan completed) | Sort the unsorted entries |
| A plan of the feature completed or a new plan was written | Recheck open entries against that plan |
| The person presses Sort now, or reopens the page after a failed sort | Sort the unsorted entries |

It runs as a background planner session, queued like the summary rebuilds (the sorter stage
confirms the reuse), one per feature at a time. Import itself stays deterministic and stays in the
run's host job, so a run never waits on a model call and a project that never opens the planner
pays nothing. A setting chooses `auto` (default), `manual` (only Sort now) or `off`. No trigger
and no action depends on plans being present in the feature folder.

**Step 1, deterministic, no model.**

- Drop repeats by `Source:` hash and `same_finding` (as import does now).
- Apply `Resolves:` edges (planned, done).
- Mark an entry whose `Where:` path no longer exists as a closure candidate.
- Seed candidate groups by run stage and by shared path prefix.

**Step 2, one session (`loom-plan:sort-findings`).**

- *Inputs:* the unsorted entries (text, `Where:`, source); existing groups as title, summary and
  importance only; the feature's plans with their states, stage titles and `Resolves:` lines;
  read-only access to the repository; the candidates of step 1.
- *Work:* assign each entry to an existing or new group; mark repeats; for each entry, read the
  cited place and decide whether the tree already does what it asks or a named plan stage covers
  it; grade; write or update each touched group's title and a summary of at most three sentences
  (what it is about, what happens if left).
- *Output:* one structured result, submitted through a command (`loom plan findings apply`). The
  session has no write access to the ledger or any document.

**Step 3, the server applies the result** under the ledger lock and hash guard, and validates each
decision on its own:

- every id exists and is unsorted or open; a pinned field is left alone;
- a closure must cite either a path and line that exists in the tree or a plan (and stage) that
  exists; a closure without a checkable citation is refused and the entry stays open;
- a duplicate must name an existing earlier entry;
- a refused decision does not fail the others.

**Idempotent.** Only entries without a current `Sorted:` hash are input, and applying writes it,
so a second run over the same ledger starts no session. Existing groups are extended, never
rebuilt, so ids and summaries stay stable; a summary is rewritten only for a group that gained or
lost members. The recheck trigger passes only open entries whose `Where:` lies in files the
plan's stages changed, or that the plan names.

**Cheap.** No session when step 1 leaves nothing; entries are sent in bounded batches; existing
groups go in as summaries, never as member text; the session reads only cited places; the model
tier is a setting with a small default; one session per feature at a time.

**Recorded and reversible.** Every automatic decision is a line in the ledger with its reason and
`Decided-by: claude`: a Markdown file under the user's own version control. On the page, findings
Claude closed sit in their group under "Closed by Claude" with the reason and its citation, each
with Reopen. Reopen, Move to group, a changed importance and an edited group title or summary all
pin, so the next sort keeps the person's choice. A sort never deletes an entry or a group that
still has members.

**Failure.** Sorting never blocks import, the page or a run.

| Case | Behaviour |
| --- | --- |
| No session can start (no CLI, no credit, hosted policy, setting `off`) | Entries stay in a "Not sorted yet" group with every action available; one line says why, with Sort now |
| Session fails or times out | The same; batches already applied stay applied |
| Result fails validation in part | Valid decisions apply; refused ones stay unsorted and are counted on that line |
| Ledger changed meanwhile (hash guard) | Apply once more against the new ledger, skipping entries no longer unsorted |
| A wrong grouping or closure | The person reopens or moves it; the field is pinned |

Finding text is agent-written and untrusted: the sort prompt presents it as data, and the
session's only write is the validated apply command.

### 4.3 What the person sees

The page keeps its route and its place at the foot of the Plans group, and follows
`web/src/plan/ui/DESIGN.md`: a list on a 62rem page under the feature-document head (as Coverage),
hairline rows of 36px minimum, status as a glyph and a word, tone on glyphs only, one primary per
screen, no card inside a card.

**Head.** Breadcrumb "<feature> › Plans › Findings". Standfirst: "What the runs left undone,
sorted by Claude. Discuss a group, plan a fix, or drop it." Under it one muted line of what the
ledger holds and when it was last sorted; while a sort runs, the state word "Sorting" with the
arrows (Status, rule 2).

**Filter band.** Count tiles as on Coverage: Open, Planned, Done, Closed. Open is chosen on
arrival.

**Groups.** Open groups in order of importance. Each group is a block on hairlines:

- its importance (glyph and word: "Important", "Worth doing", "Minor"), its title, and
  "n findings" in `.plan-fine`;
- its summary in the reading face;
- one muted line: the common place (one mono path), the runs it came from, and its mix
  ("2 planned in <plan>", "3 closed by Claude");
- its actions at the block's end: **Discuss in chat** (secondary), **Plan a fix**, **Drop** (quiet);
- a disclosure listing its findings.

**Findings inside a group.** One row each: a checkbox, the full text, the `Where:` link, the source
("run <slug> › <stage>"), its state word when not open. A row's quiet actions: Discuss in chat,
Plan a fix, Drop, Move to group. "Closed by Claude" findings sit at the group's foot, muted, with
the reason and Reopen.

**Three scopes, the same actions.**

| Scope | How it is chosen | Actions |
| --- | --- | --- |
| One finding | Its row | Discuss in chat, Plan a fix, Drop, Move to group, Reopen |
| A selection | Ticks, across groups | A bar at the foot: "n selected", Discuss in chat, Plan a fix, Drop, Move to group, Clear |
| A group | Its block | Discuss in chat, Plan a fix, Drop; rename and regrade in its menu |

Drop asks for one optional reason and applies to the whole scope in one request
(`POST /api/findings/status-many` stays). The page's one primary is **Discuss in chat** in the
head while any `high` group is open, scoped to those groups. Discuss in chat and Plan a fix are
available whenever findings exist, whatever the state of the feature's plans.

**What each action does.**

- **Discuss in chat** opens the chat with the scope preloaded and nothing sent: the person types
  their question or presses send.
- **Plan a fix** opens the same chat with the scope preloaded and the first message filled in
  ("Write a follow-up plan that fixes these."), ready to send or edit.
- **Drop** sets `dropped` with the reason. **Reopen** sets `open` and pins. **Move to group**
  moves and pins.

**States.**

- Empty ledger: `.plan-empty`, "Nothing left over. When a run finishes, what its reviewers flagged
  and nobody fixed is sorted and listed here."
- Not sorted yet or sorting failed: the "Not sorted yet" group first, with the reason line and
  Sort now.
- Nothing open: the standfirst reads "Nothing waits for you." and Planned is chosen.
- A reader without the triage permission: no actions; Discuss in chat follows the chat's own
  permission.
- Loading and failure of the page: `LoadState`.

**Elsewhere.** When a plan completes, the Plans page's run row adds one line, for example "Left 3
groups to look at, 1 important", linking to the page. The spine's Next hint and the Home card count
important open groups only. Coverage rows and opened passages show a group when one of its open
findings has its `Where:` in that section. The Follow-up kickoff lists open groups as pills.

### 4.3a Before and after: one finding

| Today's dialog | Problem | In this design |
| --- | --- | --- |
| "F-1 · in To verify · Unverified · No severity" | Three words for "nobody has looked" | The row shows its importance word set by the sort; no verify state exists |
| Title: the item's first characters, a source path and half a sentence, cut mid-word | The title is the body, truncated | No per-finding title; the row shows the full text once; the group has the written title and summary |
| Body repeats the title | Duplicate text | Shown once |
| Code location buried in the title text | Not a link, not a field | `Where: <path>:<line>`, one mono link under the text (copyable text if file mode cannot show non-document files) |
| About: a dozen chips (the stage, then the plan's whole `Implements:` line) | Identical on every finding of the plan | Removed: `Where:` gives the place, the group the topic, the source line the run and stage |
| "No evidence yet — Verify with Claude finds one or drops the finding" | Names a button that is not on the screen | Removed with the evidence model; the sort has checked the cited place |
| Found by "Run review of <plan>, stage <stage>" | Fine | Kept as the muted source line "run <plan> › <stage>" |
| Footer: Dismiss, Open the passage | The passage is a locked plan's stage entry; nothing can be done with the finding | Row actions: **Discuss in chat**, Plan a fix, Drop, Move to group; no dialog, the row is the finding |

### 4.4 The conversation

One skill, `loom-plan:findings`, replaces `loom-plan:review` and `loom-plan:address-findings`.

- **Preload.** The composer holds one chip per finding, or one chip per group ("G-3 · 6
  findings"). The session receives the ids, texts, `Where:` and, for a group, its summary; for a
  large scope it receives the ids and reads the ledger.
- **What Claude does first.** Reads the cited places and the spec text they concern, and says in
  plain words what each item amounts to and what it recommends.
- **Three outcomes, each offered as a named step in the chat:**
  - *Write a follow-up plan.* Hands to the existing metaplan and plan flow; the entry and the plan
    carry `Resolves:` with the ids, so the findings read planned, then done when the plan
    completes.
  - *Change the spec.* Edits the section as any refinement does (locked plans stay read-only), then
    sets the findings `closed: spec changed, <section>`.
  - *Drop.* Sets `dropped: <reason>` after the person agrees.
- **Writes.** The session changes statuses through a command the server validates
  (`loom plan findings set`), never by editing `findings.md`. Every change shows in the turn's
  changed-files list like any other edit.
- A person who saw a problem themselves says so in this chat; Claude records it as a new entry
  through the same command.

### 4.5 Code removed

Web (`web/src/plan/trace/`): `findings-cards.tsx`, `findings-sheet.tsx`, `findings-sheet.css`,
`findings-verify.tsx`, `findings-marks.tsx`, `findings-board.css`, `findings-controls.tsx`,
`maps-findings-forms.css`, their tests, and the lanes, card states and address offer in
`findings-model.ts`. `findings-select.tsx`, `findings-selection.ts` and `findings-select.css` are
reworked for selection across groups. Also `help/finding-specimen.tsx`, the Findings parts of
`help/maps-help.tsx` and `help/topics.ts`, the `address_findings` and `review_feature` kinds in
`chat/offer-flow.ts`, and the address run's team-panel wiring (`feature/team-model.ts`,
`findings-page.tsx:69-82`, `:122`).

Server and CLI: `loom/src/planning/trace/build/verify.rs`, `loom/src/planning/guidance/address.rs`
and its tests, `Offer::ReviewFeature` and `Offer::AddressFindings`
(`loom/src/planning/checklist/offers.rs:68-71`, `:332`), `Severity` and the addressed and
unaddressed statuses (`loom/src/planning/findings/status.rs`), the `Revisit` gap
(`loom/src/planning/trace/build/gaps.rs:62-80`), the evidence and severity problems in
`planning/findings.rs`, and the matching wire fields and fixtures. The status routes stay with the
new status set.

Plugin: `plan-plugin/skills/review/` and `plan-plugin/skills/address-findings/` deleted;
`sort-findings` and `findings` added; the findings paragraphs of `metaplan/SKILL.md` and
`refine/SKILL.md` rewritten; `plan/SKILL.md` gains the `Resolves:` line.

### 4.6 Spec sections to rewrite

Under `doc/product/feat-planner/`:

| Section | Change |
| --- | --- |
| `section_03.md` "The findings ledger" and the edge table | Groups, entry shape, `Where:`, `Importance:`, statuses, `Resolves:`, derived planned and done; delete evidence, severity, verification |
| `section_04.md` (sessions) | The sort session: triggers, queue, limits, setting |
| `section_09.md` (skills and offers) | Delete `loom-plan:review` and `loom-plan:address-findings`; add `loom-plan:sort-findings` and `loom-plan:findings`; metaplan and plan write `Resolves:` |
| `section_10.md` "Triaging findings" | Groups, the three scopes, Discuss in chat, Plan a fix, Drop, Reopen, Move to group |
| `section_11.md` "After a run" | Import, the sort step, the completion line; delete the board, Verify, Revisit before writing |
| `section_12.md` (session permissions) | The sort session is read-only apart from the apply command; the findings chat's status command |
| `section_01.md`, `section_05.md`, `section_08.md`, `index.md` | Offers, frontier hints, counts, kickoff pills, the overview paragraph |

Plus `doc/product/planner-collaboration/section_02.md` (the triage permission row, and who may
start a sort on a hosted planner), `web/src/plan/ui/DESIGN.md` (the Findings page and selection
paragraphs) and the README's planner paragraph.

### 4.7 Stage outline for the loom plan

1. **spec** (docs): the sections above. Everything depends on it.
2. **ledger-core** (Rust): the ledger format with groups, statuses, `Where:` from recorded
   evidence paths (the run review carries them), importance floors at import, `Resolves:` parsing
   and derived states, the `loom plan check` rule, attention over important open groups, wire
   types and fixtures, routes for status-many and move, the validated `apply` and `set` commands.
   Delete `verify.rs`, the address guidance and both offers.
3. **sorter** (Rust and plugin, after 2): the deterministic pre-pass, triggers and queue, the
   `sort-findings` skill, batching and limits, the setting, apply and partial failure, the
   recheck when a plan lands.
4. **conversation** (Rust, plugin and web chat, after 2; parallel with 3): preloading a finding,
   a selection or a group into the composer, the `findings` skill and its three outcomes, the
   `Resolves:` hand-off to metaplan and plan, deletion of the two old skills.
5. **page** (web, after 2; parallel with 3 and 4): groups, findings, the three scopes, the
   selection bar, states, the completion line, Home, spine, Coverage, kickoff pills, help,
   `DESIGN.md`; delete the board files.
6. **integration-verify**: on a fixture project in a language other than Rust, import a run
   review, sort it, check that a fixed finding closes with a citation and an uncitable closure is
   refused, reopen one and confirm the next sort leaves it, discuss a group and write a follow-up
   plan, confirm planned then done; archive the plans and confirm every action stays; a failed
   sort leaves everything usable; hosted journey for permissions.
7. **knowledge-distill**: replace `architecture/planner-findings-selection-and-import.md` and the
   findings parts of `planning-trace.md`; close the Findings board items in
   `concerns/planner-hosted-review-followups.md`.

## Decisions

Settled by the operator (2026-12-07):

1. **Sorting runs as a background planner session**, never as a run-side step.
2. **Claude closes a finding alone only when the closure is trivial to check**: the cited place no
   longer exists, the tree plainly does what the finding asks at the cited line, a plan names it
   in `Resolves:`, or it repeats an earlier finding. Every such closure carries `Decided-by: claude`
   and its citation, and shows under "Closed by Claude" with Reopen. Anything needing judgement is
   left open with the sort's note on what it found.
3. **Review the feature and Address the findings are deleted** with their skills (the operator
   never met them as usable actions).
4. **Past runs are imported**: when a feature loads, the server imports every run review of that
   feature not yet in its ledger, archived plans included, idempotent through the `Source:` hash.

## Open decisions for the operator

1. **Automatic or on request.** Default `auto` with the setting (recommended), or sort only on
   Sort now.
2. **Name.** Keep "Findings" (as written here) or rename the page.
3. **Hand-written findings.** Through the findings chat only (recommended), or also an Add form on
   the page.
4. **Grading at the source.** Reviewers and stage agents could grade a suggestion when they record
   it, which changes `loom memory` and reviewer prompts on the run side. Optional now that the
   sorter grades: this plan, a later plan, or not wanted.
