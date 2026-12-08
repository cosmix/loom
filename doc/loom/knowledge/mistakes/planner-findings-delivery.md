# Planner Findings Delivery

> Findings page, chip, import and plan-check mistakes from the findings rethink

## A confirm dialog read the ledger hash when confirmed

**What happened:** the Findings page dialogs captured ids and group text when opened and read the ledger hash at confirm, so a refresh behind an open dialog defeated the 409 guard.

**Why:** the hash was read live from context while the rest of the request was a snapshot.

**Prevention:** a deferred confirm sends the guard value captured with the data it shows.

**Fix:** the open ask keeps the hash (`findings-page.tsx` `useAsk`).

## A byte reserve was sized from a character cap

**What happened:** the browser reserved about 2,500 bytes for text the server adds under a 2,000-character quote cap.

**Why:** `QUOTE_CHARS` counts characters and `MAX_DELIVERED_BYTES` counts bytes.

**Prevention:** size a byte reserve as characters times four plus framing.

**Fix:** `FINDINGS_RESERVE` in `web/src/plan/chat/message-problem.ts`.

## A hidden component kept the state of its visible part

**What happened:** the selection bar showed a refused write's failure text again on the next selection.

**Why:** the component stays mounted for its live region, so hook state outlives the visible bar.

**Prevention:** when a component hides its UI and stays mounted, clear the hidden UI's state explicitly.

**Fix:** `trace/findings-select.tsx` resets the failure.

## A test awaited text that was on screen from the start

**What happened:** `timeline.test.tsx` waited with `findByText('Repository change')`, which matched the Kind filter's option before the older page loaded, and failed only under full-suite load.

**Why:** the awaited text did not depend on the awaited state.

**Prevention:** await an element only the awaited state renders, found by role (the row's own checkbox).

**Fix:** the test waits for the checkbox named `Select Edit…`.

## An offer was dropped on one of two hosted paths

**What happened:** a findings chip skipped the offer in `Post::start` only; the hosted post validated the offer again while sizing the opening.

**Why:** offer handling has a second consumer in the budget code of `collab/rooms`.

**Prevention:** `rg from_offer_id` across `collab/rooms` before changing offer handling, and drop an offer once at the top of `post()`.

**Fix:** `collab/rooms/post.rs` drops the offer before anything reads it.

## A spec sentence quoted verbatim by a brief changed on one side

**What happened:** a docs stage added a `Resolves:` sentence to the conventions block of `doc/product/feat-planner/section_03.md` without `planning/guidance/text/common_brief.md`, which must quote that block; integration-verify failed.

**Why:** nothing in a Markdown edit shows that a test compares it with another file.

**Prevention:** a stage editing section 03's conventions runs `cargo test --lib planning::guidance::tests`.

**Fix:** the brief quotes the new sentence.

## Reviewer fixes were merged without receipts

**What happened:** many suggestions integration-verify fixed still read as pending at distillation and would have been filed as open concerns.

**Why:** only some fixes got an `implemented` receipt.

**Prevention:** resolve each suggestion when its fix is made, and check every pending suggestion against the tree before recording it.

**Fix:** knowledge-distill checked them and discarded the fixed ones.

## Plan checks that could not pass

**What happened:** a criterion building the web bundle into a temporary directory and running `diff -r` against `web/dist` always differed, and a `reachable` check with a file path as `from` read "symbol not found".

**Why:** `web/dist/.source-hash` is tracked but written only by `bun run build` (`web/scripts/source-hash.mjs`), never by a bare `vite build`; source-graph file nodes answer only to the file name and stem (`context/resolve/record.rs`).

**Prevention:** a bundle comparison passes `--exclude=.source-hash`; a `reachable` `from` names a symbol or a file name.

**Fix:** disputed in the stages that carried them.

## A frozen web contract that vitest passes and the typecheck rejects

**What happened:** a contract spread a chip holding `kind` after an explicit `kind` key; `tsc -b` raises TS2783 while vitest passes.

**Why:** vitest does not typecheck, so the contract freeze did not see it.

**Prevention:** a web contract writer runs `bunx tsc --noEmit -p tsconfig.app.json` on the contract before the freeze.

**Fix:** a contract dispute.

## A new required field broke literals in frozen contract files

**What happened:** adding `findings` to `plan_session` `Attachment`, which has no `Default`, broke struct literals in three contract files the plan did not list.

**Why:** the plan pinned the field without searching for the struct's literals.

**Prevention:** a plan that adds a field to a struct without `Default` lists every file holding a literal of it, frozen ones included.

**Fix:** `findings: None` added to those literals with no assertion changed.
