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
  Note: <one line the sort left on an entry it could not settle>
  Sorted: <12-hex>
  Pinned: yes

  <the item text, unchanged>
  ```

  - `Importance:` `high | normal | low`. A group's shown importance is its highest open member's
    unless the group is pinned.
  - `Note:` one line of at most 200 characters (`text::reason` cut), written only by the sort on
    an entry it leaves open because settling it needs judgement (the operator's decision 2: "left
    open with the sort's note on what it found"). A later sort decision on the entry replaces it;
    a page action or `set` leaves it. Rendered under the entry text as "Claude's note".
  - `Status:` `open`, `dropped` or `dropped: <reason>`, `closed: <reason>`, `duplicate of F-<n>`.
    Nothing else. `Dropped(String)` is valid with an empty reason, renders as bare `dropped` and
    parses back from it; `Closed` needs a reason. The 200-character cap (`text::reason`) applies to
    the reason; a closure's trailing `(<citation>)` is never cut (D12).
    `Decided-by:` names who set a non-open status: `claude` for the sort, the person's display
    name (hosted, `req.person.display_name`) or `you` (solo, `req.person` is `None`) for a page
    action, `claude (chat)` for the findings chat. `set_status(text, id, &FindingStatus,
    decided_by: Option<&str>)`: `Some` rewrites or inserts the `Decided-by:` line, `None` leaves it,
    a status of `Open` removes it.
  - `Sorted:` `planning::trace::settle::short_hash(&planning::sections::normalized_hash(text))`
    of the entry text when it was sorted. Missing or different means unsorted.
  - `Pinned: yes` on an entry: the sort never changes its Group, Importance or Status. On a group:
    the sort never changes its title, summary or importance.
  - A `Group:` naming a group the ledger lacks reads as ungrouped, with one `findings-unknown-group`
    problem per entry.
  - Removed keys: `About:`, `Evidence:`, `Severity:`. An old ledger carrying them is reported as
    `findings-old-format` (one problem for the file, naming the first offending line) and its
    entries still parse with those lines ignored. No migration code.
  - `META_KEYS` (`loom/src/planning/findings/body.rs`) becomes exactly
    `Where: Source: Group: Importance: Status: Decided-by: Note: Sorted: Pinned:`, and a second list
    `LEGACY_KEYS = About: Evidence: Severity:` stays inside the metadata run: `body::scan` ends the
    run at the first line in neither list, so an old entry's `Status:` and `Source:` below its
    `About:` line are still read; the legacy lines are ignored and flagged once per file. Old
    statuses parse too, each counting toward the one `findings-old-format` problem and never
    `findings-bad-status`: `addressed <x>` reads `closed: <x>`, `unaddressed: <r>` reads `open`,
    `dismissed: <r>` reads `dropped: <r>`. Rendering always writes the new form.
    `findings::text::paragraph` (`opens_structure`) escapes body text that starts with any key of
    either list, so agent-written text can forge none of them.
- **D2 Where.** At import, in order: the first evidence ref the memory entry recorded (the run
  review must carry them, D3), else a leading `path[:line]` in the text, else
  `<plan slug> › <stage id>` (U+203A between single spaces; the slug from the review's
  `kinds::classify` `DocKind::RunReview { slug }`, the stage id from the item). One value. A
  candidate path counts only when it is relative, has no `..` component and no symlink component
  (`planning::paths::symlink_component`), and names a file under the repository root; a bare
  `path` without `:line` counts (`same.rs::cited` learns it and becomes `pub(super)`). A path that
  `kinds::classify` reads as `ProductSection { feature, number }` of this feature (optional
  `#anchor`) maps the entry onto that Coverage heading; no anchor, an anchor the document lacks, or
  any other path maps to no heading (`heading: null`).
- **D3 Run reviews carry evidence.** `fs/plan_review/sections.rs::select` appends
  ` (evidence: <ref>[, <ref>…])` as the last thing on an item's line when its memory entry has
  evidence refs. Only refs matching `path[:line[-line]]` with no spaces, parentheses or commas are
  written, at most three; `review_item_line(stage_name, stage_id, text)` keeps its signature and a
  new function writes the suffixed line. `planning/run_review.rs::ReviewItem` gains
  `evidence: Vec<String>`; `parse_item` strips only a trailing suffix of that exact form, so
  `ReviewItem.text` never carries it, and the `Source:` hash is computed on the stripped text (the
  run review of a DONE plan is regenerated, and a hash over the suffix would re-import its items).
  Past reviews have none; the D2 fallbacks cover them.
- **D4 Import.** `import_review` no longer reads the plan file (`About:` is gone), so a deleted or
  archived plan still imports. It creates the feature's plans directory when missing before
  `lock_plan`, which canonicalizes the ledger's parent. Importance floor: an item from
  `## Open Questions`, or whose text starts with `spec-conformance:` (`SPEC_CONFORMANCE_PREFIX`),
  is `high`; every other import is `normal`. Dedupe by `Source:` hash and `same_finding` stays;
  `same_finding` matches on `Where:` plus the word overlap it already uses: the same path with lines
  within `NEAR_LINES`, a path without a line against the same path with one, or two equal fallback
  values.
- **D5 Past runs (operator decision 4).** `planning::findings::import_pending(root, feature,
  review_paths: &[PathBuf]) -> Result<usize>` (in `planning/findings/pending.rs`; `planning`
  never imports `plan_server`) imports every given run review whose items are not yet in the
  ledger (idempotent through `Source:`), with `import_review`'s lock, dedupe and no-follow write.
  The caller is `plan_server/trace/findings_import.rs` (C3), whose `install(ctx)` is called from
  `trace::install`: it runs one pass over every feature on a background thread named
  `loom-plan-findings-import` at server start, and registers a batch hook (`ctx.on_batch`) that
  re-runs the import for each feature whose plans directory, or a run review under the top-level
  `doc/plans/` or `doc/plans/archive/`, appears in the batch. Each pass gathers
  `run_review_paths(project, slug)` (`plan_server/review/built.rs`, which looks in the plan home,
  its `archive/`, top-level `doc/plans/` and `doc/plans/archive/`) for every plan whose feature is
  this one, drops the project read guard, then calls `import_pending` through
  `findings_import::import_feature(ctx, feature) -> anyhow::Result<usize>`. Both skip when
  `ctx.read_only().is_read_only()`, and the pass stops between features once the server is
  stopping. A failure is logged with `tracing::warn!` and never blocks the page, a run or a
  route. The ledger write reaches browsers through the watcher's next batch (`TraceChanged`). The
  trace GET (`view_route.rs`) never writes. Limits, stated in the spec: a plan file moved out of
  its feature folder into the top-level `doc/plans/archive/`, or deleted, no longer names its
  feature, so its review cannot be attributed.
- **D6 Resolves.** A plan (first unfenced `Resolves:` line before `<!-- loom METADATA`, parsed like
  `planning/implements.rs`) or a metaplan entry (inside the entry span, like `metaplan.rs::covers_of`)
  lists finding ids: `Resolves: F-12, F-40`. Only plans and metaplan entries of the ledger's own
  feature count (`plan.feature == Some(feature)`; `tree.plans` is keyed by slug across features).
  The trace derives each entry's state: `dropped`, `closed` and `duplicate` from its status; an
  open entry named by a plan whose state is Done is `done` (Done wins over any other plan naming
  it), by any other non-retired plan `planned` (carrying the slug of the first such plan in slug
  order), by a metaplan entry with no written plan `planned` (carrying the entry's slug), else
  `open`. Plans count wherever they live, archive folders included. `loom plan check` reports
  `findings-unknown-resolves` for an id the ledger lacks, for unlocked plans and metaplans only.
- **D7 Attention.** "Open" for every count (Home card, spine well, Coverage, run row, Next hint)
  means trace state `open`. Home, the spine Next hint and the checklist candidates count one per
  open group whose importance is `high`, plus one per open ungrouped `high` entry.
  `actionable()`, verification (`trace/build/verify.rs`), the `Revisit` gap and
  `TraceEntry.revisit` are deleted, Rust and web (`schema-trace.ts` `GAP_KINDS` and
  `revisit`, `trace/model.ts` `revisitHead`). The `Triage` gap stays, counting the D7 attention
  number (`project.feature(f).trace.gaps`, the `GapKind::Triage` entry's count), with the label
  "Decide n findings" (web `trace/model.ts` `triageHead`, W5).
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
  Reopen calls `set_pinned(text, id, true)` beside `set_status`; Drop does not pin (D12 keeps the
  sort off entries that are not open). New: `POST /api/findings/move` `{feature, ids, hash,
  group}` (an existing `G-<n>`, or `"new"` with `title`; pins every moved entry) and
  `POST /api/findings/group` `{feature, id, hash, title?, summary?, importance?}` (pins the group).
  A group never holds more than `MAX_GROUP_MEMBERS` = 200 entries (equal to `MAX_STATUS_IDS`, so
  a whole-group Drop, Discuss or Move always fits one request): `move` answers 400 and writes
  nothing when the destination would exceed it, and `apply_sort` refuses the assignment ("group
  full"). A stale whole-group action fails the hash guard (409) with nothing written. Every bulk
  route (`status-many`, `move`) checks every id before writing: one unknown id in a request
  answers 400 and leaves the ledger byte-identical. Both are registered in `findings_routes()` (`plan_server/trace/mod.rs`) as
  `path: "/api/findings/move"` and `path: "/api/findings/group"` with the status routes' `role:
  Role::HolderOrTake` and `access: RouteAccess::Handler`, and require `Action::TriageFindings` in
  the handler through `status_route.rs::check_feature`, which becomes `pub(in crate::plan_server)`
  so the sessions stage's sort route can call it. `Decided-by:` comes from the request's person.
- **D11 Ledger writers and CLI.** Three locked writers in the new
  `planning::findings::write` (`planning/findings/write.rs`, C3), each taking the ledger lock
  (`fs/locking.rs::lock_plan`), reading the ledger fresh under it, transforming purely and writing
  with the no-follow replace `import_review` uses, all or nothing:
  `set_statuses(root, feature, ids: &[String], status: &FindingStatus, decided_by: &str) ->
  Result<()>` (an unknown id fails the call and writes nothing), `add_entry(root, feature, text,
  where_: Option<&str>, importance: Importance, decided_by: &str) -> Result<String>` (returns the
  new id), and `apply_result_file(root, feature, result: &Path, batch: &SubmittedBatch) ->
  Result<Option<ApplyOutcome>>` (D12; `None` when the result file is absent). The CLI is
  `loom plan findings set --feature <f> --ids F-1,F-2 --status open|dropped|closed [--reason
  <text>]` and `loom plan findings add --feature <f> --text <text> [--where <path[:line]>]
  [--importance high|normal|low]`, both writing `Decided-by: claude (chat)` through those writers;
  there is no `apply` subcommand (the server applies the sort's result, D14). The dispatch arm is
  written `crate::commands::plan::findings::execute(command)`, like the summary arm. `lock_plan`
  lives in `plan_lock_dir()` (`/tmp/loom-plan-locks-<uid>`), which a session's OS sandbox does not
  let it create or write: the planner server creates it at start and the sessions stage adds it to
  the solo authoring session's `allowWrite` (D14), proven by a real-sandbox probe. A hosted chat
  cannot write the docs root at all (`sandbox/filesystem.rs` `authoring()` denies it), so in a
  hosted session the findings skill describes the change and the person makes it on the Findings
  page; `set` and `add` are solo-chat commands.
- **D12 Apply rules** (`apply_sort(ledger_text, &SortResult, &ApplyContext)`, pure, applied
  entry by entry; a refused decision never fails the others). `ApplyContext` carries the
  `SubmittedBatch` (`planning::findings::apply::SubmittedBatch { entries: BTreeMap<String,
  String> }`, id to the `Sorted:` hash of the entry text the sort was given, built by
  `SubmittedBatch::of(ledger_text, ids)` when the session starts) beside the `path_exists` and
  `plan_exists` closures. Rules: an id outside the batch is refused ("not in batch"); an entry
  whose text hash differs from the batch's is refused ("changed since the sort read it"), so a
  decision derived from old text never lands on new text; ids exist (an entry dropped meanwhile
  is refused "unknown id"); a decision on an entry that is not open is refused ("not open"), so a
  person's Drop or a closure made while the sort ran is never overwritten; a decision that would
  change a pinned field is refused ("pinned"); an assignment that would take a group past
  `MAX_GROUP_MEMBERS` is refused ("group full"). A closure needs a citation the server can check:
  a relative `path[:line]` with no `..` and no symlink component that exists in the tree (line
  within the file), or a plan slug of the feature that exists (with an optional stage id that
  exists in it), or `{gone: <path>}`, accepted only when `<path>` is the path of the entry's own
  `Where:` (line dropped), is relative with no `..`, and `path_exists(path, None)` is false (the
  operator's "the cited place no longer exists"). A duplicate names an existing earlier entry; a
  new group needs a title. A closure is written `closed: <reason> (<citation>)` (`<path> no
  longer exists` for a gone citation) with `Decided-by: claude`, the reason cut so the whole
  status fits the 200-character cap with the citation intact. An entry the result leaves open
  with a `note` gets its `Note:` line (D1). Every applied entry gets its `Sorted:` hash.
  `ApplyOutcome { text, applied, refused: Vec<Refusal { id, reason }> }`.
  `apply_result_file` reads the result file and removes it under the ledger lock before applying,
  so a result is consumed once: a second call for the same session finds no file, answers
  `Ok(None)` and leaves the ledger byte-identical (a replay never creates a second group).
  What the ledger records: every closure and duplicate carries its reason, citation and
  `Decided-by: claude`; a grouping or grade made by the sort carries only `Sorted:` and is
  reversed by Move to group or a regrade, which pin. That is the audit guarantee; the page and
  help claim nothing more.
- **D13 Chat preload.** A new attachment kind `findings`, one chip per scope (a group, a
  selection or one finding), modelled on the uploaded-file chip:
  - Rust input: a third `AttachmentInput` variant `Findings(FindingsAttachmentInput { kind:
    FindingsTag, feature, ids, group, label })` (`FindingsTag` a one-value tag like `FileTag`,
    `deny_unknown_fields`); 1 to 200 distinct ids of the form `F-<n>`, `group` `G-<n>` or null,
    `label` at most 120 characters, `feature` a feature name. `uploads::resolve_for` resolves it
    against the feature's ledger (every id must exist, else the same error a missing document
    gets) into an `Attachment { kind: AttachmentKind::Findings, path: <the ledger's
    repository-relative path>, quote: <each entry as "F-<n> <text>", within MAX_QUOTE_BYTES and
    QUOTE_CHARS with the cut marker>, findings: Some(FindingsMeta { feature, ids, group, label }),
    .. }`; `AttachmentKind::Findings` is a unit variant; `Attachment` gains `findings:
    Option<FindingsMeta>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`, set
    exactly when `kind` is `Findings`, as `file` is for `File`). Every exhaustive match on
    `AttachmentInput` or `AttachmentKind` learns the variant
    (`plan_server/chat/draft_continue.rs`, `plan_server/uploads/mod.rs`,
    `plan_server/wire/tests_chat.rs`, `plan_session/attachments/{format,parse}.rs`).
  - Block format (`format.rs`, read back by `parse.rs::parse_unwrapped`): a header line
    `[n] findings <ledger path> F-1,F-2[ group=G-3] "<label>"` (escape `\` and `"` in the label as
    `file_header` does) followed by the quote lines; `parse_header` branches on it before the
    generic header, as it does for `file`, and restores `findings`. A round-trip test lives in
    `plan_session::attachments`.
  - Web: `FindingsDraft { kind: "findings", feature, ids, group, label }` joins `ChatAttachment`
    only (`attachments/types.ts`), never `AttachmentDraft`, whose readers (reading and review
    screens) read `text`, `path` and `lines`; the chat files that already handle `FileDraft`
    learn it (`chat/chips.tsx`, `chat/commands.ts` `toAttachmentInput`, `chat/composer-hooks.ts`,
    `chat/room-send.ts`, `chat/model.ts`, `chat/resend-control.tsx`, `attachments/atoms.ts`
    `identical()`, so a second Discuss on the same scope adds no second chip). Schemas
    (`api/schema-chat.ts`): a `findingsAttachmentInputSchema` member of the input union beside
    the file one; `chipKindSchema` gains `findings` and `attachmentSchema` an optional
    `findings: {feature, ids, group, label}`; the strict draft storage schema in
    `chat/drafts.ts` and `chat/chip-label.ts` (`G-3 · 6 findings`, `F-12`, `3 findings`) too.
  - Both send paths carry the chip as a `findings` input, never a summary. Solo: `commands.ts`
    `toAttachmentInput` gets an explicit `findings` branch before its summary fallback (today the
    last branch turns anything not `file` or `source` into a `summary` input). Hosted:
    `room-send.ts` `attachmentsOf` splits on `kind !== "file"` and hands the rest to
    `roomAttachmentFields(documents: AttachmentDraft[])`; findings drafts take their own branch
    beside files (`toAttachmentInput(findings)` into `attachments`, `asDelivered` with `findings`
    meta into `shown`), never `roomAttachmentFields`. Tests drive a real first send through each
    path and assert the posted input is `{kind: "findings", feature, ids, group, label}`.
  - The input carries its `feature`; `resolve_for` reads that feature's ledger only, so two
    features that each hold an `F-1` resolve to their own entries (C3 tests it with features
    `alpha` and `beta`).
  - Discuss in chat (`web/src/plan/findings-chat/discuss.ts`), in this order, as `discussDoc`
    (`files/doc-heading-view.tsx`) does: `revealChat(store)`; refuse with `elsewhereRefusal`
    (`chat/offer-flow.ts`) when `elsewhereSessionAtom` is set; when the draft already holds
    `MAX_ATTACHMENTS` attachments, set `offerErrorAtom` to `ATTACHMENT_LIMIT_NOTE` and stop before
    touching anything (`chat/pending-draft.ts` would otherwise cut the new chip silently); clear
    `offerErrorAtom`; `addAttachmentAtom`; `focusComposerAtom`. Nothing is sent. Plan a fix also
    sets the draft text to `Write a follow-up plan that fixes these.` when the draft text is empty
    (typed text is never overwritten).
  - The server starts a chat whose first message carries a `findings` attachment with the skill
    `loom-plan:findings` (new `AuthoringStart::Findings { ids, group }`), whatever the offer field
    says: `plan_server/guidance/provider.rs::authoring_start` checks `parse_unwrapped(text).1` for
    a findings attachment before it matches the offer.
- **D14 The sort session.** `SessionKind::FindingsSort`, a background session. A new
  `SessionKind::is_background()` (`Summary | FindingsSort`, in `plan_session/kind.rs`) replaces
  every `== SessionKind::Summary` and `!= SessionKind::Summary` test, none of which the compiler
  flags: `bridge/start.rs` (a sort would otherwise replace the person's chat), `bridge/gate.rs`
  (`check_capacity` and `with_gate`), `bridge/recovery.rs`, `bridge/ending.rs`,
  `bridge/publish.rs` (a sort gets no chat snapshot), `bridge/driver.rs`, `bridge/opening.rs`,
  `plan_session/permission.rs` (a background session's permission prompt is auto-denied, never
  left waiting for a person), `plan_server/chat/{access,release}.rs`,
  `plan_server/chat/background/groups.rs`, `plan_server/review/turn_routes.rs`,
  `plan_server/commands/owner.rs` and `plan_server/summaries/rebuilds/session.rs` (the summary
  scheduler ignores `FindingsSort` session ends; `rg -n "SessionKind::Summary" loom/src` lists
  them all). `check_capacity` treats `is_background()` sessions as the one background slot, so a
  sort never blocks a chat and a chat never blocks a sort; its Busy text reads "a background
  session is running". A sort is always a Claude bridge session, whatever `plan.summary_backend`
  says. The slot guards bridge sessions only: a codex summary runs outside the bridge and may
  overlap a sort. That is accepted: the two write disjoint files (`doc/loom/summaries/` and the
  ledger, the ledger only from the server process), and the slot exists to bound bridge sessions,
  never to serialise every model call (a codex summary already overlaps chats). Its model and
  effort are the summary session's (`GuidanceModels`). A project-wide FIFO queue of
  features (`plan_server/findings_sort/`, installed from `plan_server/routes.rs::install_all`
  beside `summaries::install`, its handle in `plan_server/services.rs`) runs at most one sort at
  a time and waits while the slot is busy, retrying when a background session ends. A sort run
  covers every eligible id: it snapshots the ids at its start (unsorted ids for a sort, open
  unpinned ids for a recheck), sends them in batches of at most 40, never sends an id twice in
  one run (a refused id waits for the next run), and ends when the snapshot is exhausted or a
  batch applied nothing. Every phase change (queued, running, failed, idle) broadcasts
  `TraceChanged { feature }` so a mounted page refetches without any file changing. Triggers:
  a trace load (`trace_route`, by a reader who can `TriageFindings`, on a writable server) that
  finds unsorted open entries (setting `auto`); the Sort now route `POST /api/findings/sort
  {feature}` (`Role::Viewer` plus the `TriageFindings` check in the handler, any setting but
  `off`, which answers 409 with a reason); and a plan of the feature turning Done, seen by a batch
  hook that keeps each feature's set of Done plan slugs (baselined at install) and requests a
  recheck of the feature's open, unpinned entries whether or not they carry `Sorted:`. A failed or
  partial sort is not retried by the next trace load while the feature's unsorted set is
  unchanged; a sort still running after 20 minutes is ended and reads failed. Setting
  `plan.findings_sort` = `auto` (default) | `manual` | `off`, a project/user key beside
  `plan.summary_backend`. The session reads the repository with Read, Grep and Glob, cannot edit
  documents and has no Bash: it writes its result JSON with the Write tool to the session-private
  `<runtime drafts>/findings-sort-<session id>.json` (the guidance names it), and its OS sandbox
  lets it write only the runtime drafts. The server applies the result when the session ends
  (the proposal's "the server applies the result"): the real spawner keeps each session's
  feature and `SubmittedBatch`, and its `finish` calls
  `planning::findings::write::apply_result_file` in the server process, which holds the ledger
  lock and the publish path; a missing file reads "ended without a result", a malformed one
  "the result could not be read". Each batch entry the guidance hands over carries
  `where_exists` (computed by the server), so the sort can propose a gone closure. Existing groups
  go in as id, title, summary and importance only. The queue state lives in
  memory (a restart forgets queued features and failed states; recovery ignores the end of a sort
  session it does not know); a server stop ends a running sort through a shutdown hook
  (precedent: `plan_server/trace/settle_queue.rs`).
- **D15 Page copy.** Breadcrumb "<feature> › Plans › Findings". Standfirst "What the runs left
  undone, sorted by Claude. Discuss a group, plan a fix, or drop it." Importance words:
  "Important", "Worth doing", "Minor". Filter tiles: Open, Planned, Done, Closed. Empty ledger:
  "Nothing left over. When a run finishes, what its reviewers flagged and nobody fixed is sorted and
  listed here." Nothing open: "Nothing waits for you." Unsorted group title: "Not sorted yet".
  Claude's closures sit under "Closed by Claude" in their group, each with Reopen.
- **D16 The proposal's step 1.** Its deterministic pass is the import's dedupe (`Source:` hash and
  `same_finding`), the trace's `Resolves:` derivation (D6) and the `where_exists` flag the sort
  guidance carries per entry (D14). Seeding candidate groups by run stage and path prefix is left
  to the sort session, which receives each entry's `Where:` and `Source:` (stage id); no code
  seeds groups.

## Pinned wire shape (trace)

The Rust wire (`loom/src/plan_server/wire/trace.rs`) and the web schema
(`web/src/plan/api/schema-trace.ts`) change together. `loom/src/plan_server/wire/fixtures/trace.json`
is serde output of the fixture project built in `loom/src/plan_server/wire/trace/tests.rs`
(`fixture_view`, feature `demo`, its `LEDGER` constant): never hand-edit it and never run a
formatter over it. Regenerate it with
`LOOM_WRITE_FIXTURES=1 cargo test --manifest-path loom/Cargo.toml --lib trace_fixture`, then
`cp loom/src/plan_server/wire/fixtures/trace.json web/src/plan/api/fixtures/trace.json`, and check
`cmp` of the two (both prettier and oxfmt ignore the web copy). The core stage's `LEDGER` holds
G-1 (F-1, F-2, importance high), G-2 (F-3), one ungrouped entry, entries in every trace state
(one open entry named by the fixture plan's `Resolves:` reads planned; one open entry carries a
`Note:`), at least three frontier
items (`help/sample-trace.ts` and the planner frontier test read them), and keeps the fixture
document with `my_calls` and `open_questions` that the planner-chat-guidance plan's
open-items-prompt contract reads.

```text
FindingView      { id, title, text, where: string|null, source: string|null,
                   group: string|null, importance: "high"|"normal"|"low",
                   status: { kind: "open"|"dropped"|"closed"|"duplicate", detail: string|null },
                   decided_by: string|null, note: string|null, sorted: bool, pinned: bool }
TraceFindingView { finding: FindingView,
                   state: "open"|"planned"|"done"|"dropped"|"closed"|"duplicate",
                   plan: string|null,          // slug of the resolving plan
                   heading: NodeRef|null }     // Coverage heading from a spec Where
FindingGroupView { id, title, summary, importance: "high"|"normal"|"low", pinned: bool,
                   members: string[] }         // entry ids, ledger order
TraceView        { …, findings: TraceFindingView[], finding_groups: FindingGroupView[],
                   findings_sort: FindingsSortView, … }   // findings_sort: sessions stage
FindingsSortView { state: "idle"|"queued"|"running"|"failed"|"off"|"manual",
                   detail: string|null, unsorted: number }
```

Rust names: `FindingStatusView { kind: FindingKindView, detail: Option<String> }`,
`FindingKindView::{Open, Dropped, Closed, Duplicate}`, `FindingStateView::{Open, Planned, Done,
Dropped, Closed, Duplicate}`, `ImportanceView::{High, Normal, Low}`, all
`#[serde(rename_all = "snake_case")]`. The web schema exports `FINDING_KINDS`, `FINDING_STATES`
and `IMPORTANCES` and deletes `SEVERITIES`, `FINDING_CHECKS`, the `revisit` field and the
`"revisit"` member of `GAP_KINDS`. `findings_sort` is attached by `view_route.rs` after the view
is built from the cached trace and is excluded from the view's `changed()` comparison, so a queue
change never forces a trace rebuild.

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
light and one dark theme (`scripts/plan-screens.sh`) in integration-verify, which rebuilds
`web/dist`; a code stage's UI checks are jsdom tests. Record design decisions with
`loom memory decision`.

## Tests and gates every stage keeps

- Lazy chunks need `findBy` queries in tests. `web/src/plan/trace/findings-page.tsx` keeps its file
  name and lazy import (`web/scripts/bundle-rules.json`, `web/scripts/bundle-check.test.mjs`).
- `web/scripts/plan-journeys-kit.mjs` `repeatedLabels` (line ~343) fails a button label repeated
  outside the chat; it compares `innerText`, so an `aria-label` does not help. Its skip selector
  (line ~329) skips `.maps-actions button`: the Findings page keeps the `maps-actions` class on
  every per-row action container, or W5 updates that selector and its comment (lines ~318-329) to
  the new row class in the same change.
- `help/topics.ts` parses sample data at import (`help/sample-trace.ts`); the help sample trace
  must match the new schema, including `findings_sort` once the sessions stage adds it.
- The help dialog's search (`help/help-dialog.tsx` line ~64) matches only a topic's `label`,
  `description` and `intro`: a word the findings topic must be found by goes in one of those.
- The trace fixture twin follows the procedure in "Pinned wire shape"; never format or hand-edit
  either copy.
- The repository's own ledger `doc/plans/planner-collaboration/findings.md` is old-format: `loom plan check` reports one
  `findings-old-format` problem for it after the core stage, which acceptance tolerates; never
  rewrite it in a code stage.
- `loom/maintainability-baseline.txt`: a file or function you shrink lowers its own row in the same
  change; never raise a row. Files stay under 400 lines, functions under 50.
- Never rebuild `web/dist`; integration-verify does.
- Finding text is agent-written and untrusted: render it as text (`Untrusted`), never as markup;
  the sort prompt presents it as data.
