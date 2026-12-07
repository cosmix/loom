# Planner Rooms And Reviews Followups

> Rooms, reviews, inbox: unrun checks and open review suggestions

## Not Yet Run Outside the Sandbox

No stage could run these; each closes when an operator run on the host passes.

- `scripts/hosted-journeys.sh` (including `rooms`, `rooms-prompts`, `comments`, `reviews`,
  `inbox`): the planner cannot create its save-lock probe in `/tmp/loom-plan-locks-<uid>`. The
  scripts for these journeys have never run, so their steps are unverified.
  The hosted review plan added `journey-inbox.mjs`, `journey-levels.mjs` and `journey-restart.mjs` edits that share the limit. Its screens were instead shot at 1440 and 390 wide on a solo server with the hello frame rewritten hosted (Home order, the findings To verify lane, Only listed domains, Working together help, the empty inbox and the Attach menu showed no layout defect); the operator command rows scroll sideways at 390 on purpose.
- `bun web/scripts/rooms-restart.mjs` and
  `bun web/scripts/live-load/room-run.mjs loom/target/debug/loom <out> --people 20 --seconds 120`.
  Unmeasured: room message p95 400 ms, comment arrival 1 s, inbox item 2 s, "your turn" pill
  200 ms. If room p95 passes 400 ms, revisit the 2 s pre-turn write on the shared driver thread.
- `cd web && bun run test:browser`: Chrome cannot create its singleton socket.
- `cargo audit` and `cargo deny check advisories`: left to CI's jobs.
- `LOOM_TEST_REQUIRE_SANDBOX_FREE=1` confinement tests: 26 fail in a host job that cannot nest
  srt, lacks `ccache` and has no seeded Go, Gradle or Maven caches.

`rooms-restart.mjs` is also in no workflow. Closes when a nightly job runs it.

## Unverified Against the Real Claude CLI

Stop in a room presses Escape once to clear a pasted, unsubmitted message
(`plan_session/bridge/interrupt.rs`). If one Escape leaves the text in the box, the next paste
appends to it and submits the stopped text. Closes with a real-CLI check of that case.

## Suggestion Credit on a Closed Document

An accepted suggestion credits suggester and accepter through `Author::Suggestion` for an open
document. For a closed one the version history credits whoever the live writer names, and only
the thread's record says "accepted by". Revisit if people read credit from history for closed
documents.

## Rooms: Open Review Suggestions

- A slash command sent to a dormant room that keeps its offer is appended after the offer opening,
  reaches Claude as text and does not run (`collab/rooms/deliver.rs`, `opening.rs`). Refuse it
  while there is no session and an offer, or launch without the offer.
- A crash while a chat is wrapping up leaves it idle with `ended_by` set, so the person's End is
  dropped (`rooms/restart.rs`). End such chats in recovery or clear `ended_by`.
- Attachment bodies follow the room block, and the session brief neither labels quoted attachments
  untrusted nor says that only the first `loom-room` block counts. Quote prefixes stop a fence
  from closing the real block (`rooms/compose.rs`, `planning/guidance/text/common_brief.md`).
- `presence::raise` queries open prompts on every 1 s tick; keep them in the worker instead.
- `records/turns.rs::running_turns` is public and used only by tests.
- `chat/controls.rs` passes `own = true` for non-room Withdraw and Permission without checking
  authorship; harmless while `on_chat` requires the holder.
- `chat/returned.rs::persist_hosted` is unreachable since the hosted planner ignores
  `InputReturned`; delete the hosted branch.
- Test gap: the chat-frame scope contract stays green when only the `ChatFrame::Session` arm reads
  the published chat at send time, because it never interleaves another session's session delta.
- Child-row inserts other than `insert_message` take `feature` from the caller without checking the
  parent row, and several accept a missing parent id. Check it when a caller outside the owning
  module appears.

## Comments, Reviews and Settle: Open Items

- A `record_snapshot` failure after `Versions::make` undoes the Settled line but leaves a settled
  version with no snapshot: history shows a settle that was refused and approvals read stale
  (`trace/settle_hosted.rs`). Write a compensating version or mark that one.
- If the transaction after `replace_from` fails, a suggestion stays `accepting` until the next
  start (`comments/suggest.rs`). Retry or settle inline.
- `replace_from` and anchor mapping cannot tell identical repeated lines apart; the expected-text
  check bounds it. A per-path log of edit hunks since the base would remove it.
- The `loom-plan-reviews` worker waits in a loop while live documents are not installed; if their
  installation fails it spins until stop, and withdrawal relies on the panel's rechecks.
- Review summary "2 of 3 approved" counts every reviewer row, unrequested and withdrawn included
  (`web/src/plan/reviews/review-summary.tsx`). Product section 06 does not say whether only asked,
  non-withdrawn reviewers belong in the denominator. Needs a product decision.
- Test gaps: the summary-thread contract stays green when placement keeps only each thread's first
  anchor, and the staleness contract injects `changed_since`, so it cannot catch a
  text-comparing implementation.

## Inbox and Last Seen: Open Items

- `last_seen` is keyed `(person, doc_key)` and `plan:<slug>` carries no feature, so two features'
  plans with one slug share a row. Kept because duplicate slugs are reported as conflicts.
- Granting an owner changes superowners' unrequested-answer items but refreshes only the subject;
  their counts stay stale until their next event or reconnect (`inbox/subscriber.rs`).
- A claimed pending grant keeps the invitation's time, so a person who read that feature's role
  item since may get it already read, or not at all after the read period. A non-raising claim of
  an equal role still shows an item, and `settle_pending_grant` rewrites only `granted` rows.
  Read from the code, not reproduced; needs a product decision (the People panel shows that time).
- `GET /api/seen` writes version pins and the first-open baseline. It touches only the caller's
  rows, but a GET with side effects can be triggered by prefetch.
- Last seen compares version ids: a document whose text equals the seen version but whose latest
  id differs (for example after a branch commit) may be listed with an empty diff. Not reproduced.
- `inbox/read.rs::mark` reads superowners with SQL over `levels`, missing configured ones; only
  contract tests call it. Remove it or use `derive::superowners`.
- The route sender is registered after the worker thread starts (`inbox/subscriber.rs::install`),
  so a worker that exits first leaves a stale entry for that context key.

## Web Tests Behind Lazy Boundaries

`InboxPlace`, `ReviewSummary`, `EditMode` and the trace pages sit behind `React.lazy`, and not
every test that renders them preloads the chunk. If one flakes in a full run, preload it in
`beforeAll`.

## Proposal: Carry Criterion Fields Through a Dispute Replacement

A string replacement accepted for an extended criterion drops its `timeout_secs`
([the mistake](../mistakes/planner-rooms-and-reviews.md#a-replacement-criterion-lost-its-timeout)).
Proposal, not built: keep the original criterion's other fields unless the replacement sets them,
or refuse a bare string for an extended criterion.

## Proposal: Warn When a Fix Removes a Pinned Wiring Literal

Reviewed fixes renamed two calls that earlier stages' wiring pinned, and only integration-verify's
aggregated wiring failed, one dispute per owning stage. This recurs
([Pinned Literals](../mistakes.md#pinned-literals-the-maintainability-ledger-and-wiring-checks)).
Proposal, not built: when a stage's change removes a literal that a completed stage's wiring pins,
`loom check` names the pattern and the owning stage.
