# Planner Findings Selection And Import

> Findings ledger, import, Resolves, routes, sort session, findings chat, page

## Overview

Sorted findings. A run's leftover review items are imported into `doc/plans/<feature>/findings.md`; a background planner session (the sort) groups them, merges repeats and closes what the tree or a plan plainly settles; the Findings page acts on one finding, a selection or a group; Discuss in chat preloads a chat; a plan that fixes findings carries `Resolves:`. Code: `planning/findings/` (ledger, import, apply, locked writers), `plan_server/findings_sort/` (queue, session, route), `plan_server/trace/` (page routes, past-run import), `web/src/plan/trace/findings-*`, `web/src/plan/findings-chat/`. The trace that carries it: [Planning Trace](planning-trace.md#findings-ledger).

## Ledger format

One plain Markdown file per feature. Entries are `## F-<n> <title>`, groups `## G-<n> <title>` in the same file; `planning::findings::parse` branches on the prefix and any other level-2 heading is `findings-bad-entry`. Metadata lines follow the heading, in the order of `META_KEYS` (`body.rs`): `Where:`, `Source:`, `Group:`, `Importance:`, `Status:`, `Decided-by:`, `Note:`, `Sorted:`, `Pinned:`; a group carries `Importance:`, `Pinned:` and a summary paragraph.

- `Status:` is `open`, `dropped[: <reason>]`, `closed: <reason>` or `duplicate of F-<n>` (`status.rs`). Reasons are one line, at most 200 characters; a closure's trailing `(<citation>)` is never cut.
- `Decided-by:` names who set a non-open status: `claude` (sort), `claude (chat)` (CLI), `you` (solo page) or the person's display name; a name starting with `claude` gets `(person)` appended (`status_route.rs` `person_name`).
- `Importance:` is `high`, `normal` or `low`. A group shows its highest open member's unless the group is pinned.
- `Sorted:` is the short hash of the entry text the sort read; missing or different means unsorted. `Note:` is the sort's one line on an entry it left open.
- `Pinned: yes` on an entry keeps its group, importance and status from the sort; on a group, its title, summary and importance. A person's move, group edit and reopen pin.
- A `Group:` the ledger lacks reads as ungrouped with `findings-unknown-group`. `About:`, `Evidence:`, `Severity:` (`LEGACY_KEYS`) and the statuses `addressed`, `unaddressed`, `dismissed` parse as `closed`, `open`, `dropped`, with one `findings-old-format` problem per file; rendering writes the current form. Body text starting with a key of either list is escaped, so agent text cannot forge metadata.

## Import and past runs

An item of a run review's `## Open Findings` or `## Open Questions` becomes one entry. `Source: REVIEW-PLAN-<slug>.md#<anchor> (<stage id>, <12-hex of the item text>)`; the title is cut at a word boundary with an ellipsis (80 characters).

- **Where** (one value): the item's first recorded evidence ref, else a leading `path[:line]` in its text, each only when it is a relative file under the root with no `..` or symlink component; else `<plan slug> › <stage id>`. `fs/plan_review/sections.rs` writes the `(evidence: <ref>, …)` suffix (at most three refs) and `planning/run_review.rs` strips it before hashing. A `Where:` of this feature's `section_NN.md#<anchor>` maps the entry onto that Coverage heading.
- **Importance floor**: open questions and `spec-conformance:` items are `high`, the rest `normal`.
- **Dedupe**: a known `Source:`, or `same_finding` (`same.rs`) against any entry whatever its status. Same place: the same path with lines at most `NEAR_LINES` (30) apart or either side without a line, or two equal fallback values; similar: at least 5 shared claim words covering three fifths of the smaller claim.
- **When**: at plan completion (`fs/plan_lifecycle.rs` calls `import_run_review`, so the ledger is an uncommitted change in the main checkout), and from the server (`plan_server/trace/findings_import.rs`): one pass over every feature at start on the thread `loom-plan-findings-import`, then a batch hook for features whose plans directory or a top-level run review changed. A read-only server imports nothing and the page's empty state says so. The trace GET never writes.
- A plan deleted, or moved out of its feature folder into the top-level `doc/plans/archive/`, no longer names its feature, so its review is not attributed.

## Resolves and finding states

A plan (first unfenced `Resolves: F-1, F-2` line before `<!-- loom METADATA`) or a metaplan entry (inside its span) lists the findings it fixes; only the ledger's own feature counts. The trace derives each entry's state (`trace/build/ledger.rs`): `dropped`, `closed`, `duplicate` from the status; an open entry named by a Done plan is `done`, by another non-retired plan `planned`, by a metaplan entry with no written plan `planned`, else `open`. No status is written for planned or done. `loom plan check` reports `findings-unknown-resolves` on unlocked plans and metaplans.

Attention counts (Home card, spine Next hint, `Triage` gap, checklist candidates) are one per open group of importance `high` plus one per open ungrouped `high` entry (`Trace::attention_groups`, `attention_findings`).

## Routes and CLI

| Route (`POST`) | Effect |
| --- | --- |
| `/api/findings/status`, `/status-many` | `{kind: "open"}` reopens and pins; `{kind: "dropped", detail}` acts on open entries only, so a bulk drop never overwrites a cited closure; 1 to 200 distinct ids, all or nothing |
| `/api/findings/move` | into `G-<n>`, or `"new"` with a title (pinned, highest importance of its members); pins every moved entry; a group holds at most `MAX_GROUP_MEMBERS` (200) |
| `/api/findings/group` | edits title, summary (capped) or importance and pins the group |
| `/api/findings/sort` | Sort now; `Role::Viewer`, the handler checks `TriageFindings` and read-only; 409 with a reason while the setting is off |

The first four are `HolderOrTake`, require `Action::TriageFindings`, compare the ledger hash the trace carries (409) and save through `files::save::save_gated`, which compares the disk hash in hosted mode too (a locked disk writer can outrun the live text).

`loom plan findings set --feature <f> --ids … --status open|dropped|closed [--reason]` and `… add --feature <f> --text … [--where] [--importance]` are the solo chat's writers (`commands/plan/findings.rs`, `Decided-by: claude (chat)`). Solo authoring sessions get allow rules for both and a write grant on `plan_lock_dir()`; a hosted chat cannot write the ledger, and the page offers it no Close or Add. `planning/findings/write.rs` holds the locked writers (`set_statuses`, `add_entry`, `apply_result_file`): ledger lock, fresh read, pure transform, no-follow replace, all or nothing.

## Apply rules

The sort is never trusted: `apply_sort` (`planning/findings/apply.rs`) checks each decision against the ledger as it stands and applies it whole or refuses it. Refused: an id outside the `SubmittedBatch`, text changed since the sort read it, an entry that is not open, a pinned field, a full group. A closure needs a citation the server can check (an existing `path[:line]`, a plan of the feature with an optional stage, or `gone` for the entry's own `Where:` path that no longer exists); a duplicate names an earlier entry. Applied entries get `Sorted:`. A recheck records no `Sorted:`, group or importance on an entry that was unsorted when its batch was built and stays open (it only writes or clears its `Note:`), so the next sort still groups it. `apply_result_file` removes the result file under the ledger lock before applying, so a result is consumed once.

## The sort queue

`plan_server/findings_sort/` holds a project-wide FIFO of features, one sort at a time, in memory (a restart forgets queued and failed states). The queue reaches sessions only through `SortSpawner` and calls it under its own lock (all but `changed`), so a bridge listener passes a session's end to a worker thread and never calls back into the queue. A run snapshots its ids (open unpinned unsorted ones for a sort, all open unpinned ones for a recheck), sends batches of at most `MAX_BATCH` (40), never an id twice, and ends when the snapshot is exhausted or a batch applied nothing. The ids come from the ledger file, never the project snapshot, because the watcher has not seen the sort's write yet.

- **Triggers**: a trace load by a reader who can triage, on a writable server, with unsorted entries (setting `auto`); Sort now (any setting but `off`); a plan of the feature turning Done (a recheck, under `auto` and `manual`).
- **No retry loop**: a failed unsorted run, or one that leaves ids unsorted, latches the hash of that set so a page load does not retry it; a recheck never latches. A run past 20 minutes is stopped and reads failed; its late result is still applied.
- **Phases** (`idle`, `queued`, `running`, `failed`, `off`, `manual`) travel as `TraceView.findings_sort`, attached by `view_route.rs` outside the cached trace; each change broadcasts `TraceChanged`. A failure's detail tells apart no session, the bridge's end reason, no result, an unreadable result, an unwritable ledger and a timeout. An unreadable `plan.findings_sort` sorts nothing and says so.
- **Session**: `SessionKind::FindingsSort` is a background kind (`is_background()`, `Summary | FindingsSort`): it takes the one background slot, never replaces or blocks a chat, publishes no chat snapshot and has permission prompts auto-denied. The summary scheduler has no periodic retry of a `Busy` start, so a sort's end calls `slot_freed`. It gets the `sort-findings` skill, the summary session's model and effort, Read, Grep and Glob, and no Bash.
- **Result file**: `<runtime>/findings-sort/<session id>/result.json` (`kind::sort_result`), which only that session may write (OS sandbox, permission rule and `guard` `check_sort_write`): `drafts/` is writable by authoring sessions, which could forge `Decided-by: claude`, and the session directory is removed before `BridgeEvent::Ended` is published. The server applies it when the session ends; the directory is swept at install and shutdown.

## The findings chat

Discuss in chat adds one chip of kind `findings` (`{feature, ids, group, label}`) to the draft and sends nothing; Plan a fix also prefills "Write a follow-up plan that fixes these." into an empty box (`findings-chat/discuss.ts`; a hosted room's box keeps its words in `roomDraftsAtom`). The server resolves the chip against that feature's ledger only into a quoted `Attachment` (`findings: Some(FindingsMeta)`), and a chat whose first message carries one starts `loom-plan:findings` whatever offer came beside it (`AuthoringStart::Findings`; `plan_server/guidance/provider.rs`). The chip's feature scopes a chat that has none; a chat of another feature is refused. The opening quotes up to 40 entries as data and names the rest. A hosted room reserves the generated opening's bytes (`rooms/opening.rs`). The skill reads the cited places, recommends follow-up plan, spec change or drop, and changes nothing until the user picks. A new attachment kind must also widen the web's `lastMessageSchema.attachment` (`api/schema-rooms.ts`), or a hosted chat list frame fails to parse.

## The Findings page

`/f/<f>/findings` (`trace/findings-page.tsx` and the `findings-*` files; the look is in `ui/DESIGN.md`): four filter tiles (Open, Planned, Done, Closed) over blocks in the order Not sorted yet, groups by importance, Not in a group. Claude's closures sit at the foot of their block with Reopen.

- A group's actions take its open, planned and done members and leave set-aside ones alone; Drop and Plan a fix leave out done ones too.
- A dialog keeps the ledger hash held when it opened, so a refresh behind it still ends in 409. The hash comes with the trace (`ledger-hash.ts`), never from a second read. One findings write runs per store.
- Actions depend on the ledger and the reader's role only: no button for a reader who cannot triage, a disabled one with its reason when the write cannot run.
- Sort now sits in the Not sorted yet block head, else beside the sort line. Gate it on `findings_sort.unsorted`: the block also holds pinned and closed entries the route ignores.
- Rows and blocks are memoized (the web build has no React Compiler; ticking 201 rows re-rendering each takes seconds).

The metaplan's Findings row adds one line for what the newest completed run left (`feature/run-leftovers.ts`). Coverage rows and opened passages list each open finding mapped to the heading (`trace/heading-findings.ts`).
