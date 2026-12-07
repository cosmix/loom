# Planner Hosted Review Followups

> Open items: presence, findings board, drafts, sandbox limits

## Presence

- Recipients' `SeePresence` is not rechecked for relays, replays or `gone` frames, and binary frames bypass the hub frame filter (`presence/replay.rs`, `ws/binary.rs`). Unreachable today: every role permits `SeePresence` and `role_of` is `None` only for an invisible feature. A tab still registered on a feature that becomes invisible would keep receiving. The path is not traced.
- `presence/deliver.rs` `send_follow_moves` cannot tell when the hub frame filter refuses `FollowMoved` (`PlanHub::send_to_conn` returns `()`, `ws/hub.rs`). A destination that turns invisible between `require_id` and the filter leaves the follower with its edge already cleared and no `Follow{None}`, so its Following banner and editor follow lock stay until Stop (a microsecond window). The fix is a hub API that reports the refusal; sending `Follow{None}` unconditionally would clear the web follow before `follow_moved` arrives.
- The reading-view `data-faded` assertions (`live/pointer-review.contracts.test.tsx:137`, frozen, and `live/pointers.test.tsx`) cannot fail: nothing sets the attribute on the reading overlay (only editor carets in `editor-binding.ts` do). Behaviour is pinned by the neighbouring assertions. Assert the chip's visibility instead.
- `live/presence-card.tsx` re-exports `presenceName`, which only adds indirection (import from `person-place.ts`). The Working together help scene (`help/together-help.tsx`) builds the people-facts span by hand because `PersonFacts` needs a `LivePresenceEntry`, so it can drift from `presence-card.tsx`.
- The edge chip of a pointer is mouse-only (`pointer-display.tsx`, `tabIndex -1` in an aria-hidden layer). A full-mode pointer sample after switching to summary of the same document still passes `anchored_on`; harmless.
- The solo `.plan-avatar` in `header/header.css` uses oklch literals and a hue variable against `ui/DESIGN.md`'s no-colour-literal rule; `live/people-card.css` keeps raw pixel values that have no token.

## Findings board

- Bulk dismiss can dismiss "Could not address" findings in Yours to decide, while a single finding's dialog offers only Reopen for them (`trace/findings-selection.ts`, `findings-sheet.tsx`). Excluding them changes the four-checkbox assertion in `findings-board.test.tsx`; decide whether the two paths agree or record the choice.
- The two lanes each draw a checkbox named "Select all in lane"; add the lane name (`findings-cards.tsx`).
- The "offered once a plan has started running" line under To verify also shows under an empty lane (`findings-verify.tsx`); show it only when the lane has cards.
- Both `OfferButton` and `findings-verify.tsx` draw the verify action; delete the local button once `OfferButton` takes a label and an always-button mode.

## Drafts and uploads

- `Files::landed` runs `git rev-parse` for every non-live targeted draft on each `stored()` read and publish while the drafts mutex is held. Bounded by the 30-day sweep; cache per publish if draft counts grow.
- The contract `landed_contract_tests::an_uncommitted_or_live_draft_stays_while_a_committed_one_lands` stores `live: true` with no running session and expects the draft to stay, which rules out testing the flag against the running ids; the server-start sweep clears the flag instead. A change of that contract would let `landed` test `draft.live && running_ids`.
- `plan_server/tests/hosted_reads.rs` `test_attachments_require_address_claude_for_a_feature_chat` no longer asserts that a viewer is still refused an upload once the chat's feature is removed (the owner's answer became 200); add a one-line viewer 403 assertion.
- `hosted/check.rs` `fetch_mode` has an unknown-mode arm that `check()` cannot reach, because the enum gate in `user_config/keys_hosted.rs` reports first. It keeps the report-not-default rule; `WEB_FETCH_MODES` and `fetch_mode` must list the same values.

## Home and sandbox limits

- The standalone table's phone layout uses a viewport `@media` query (`home/standalone-table.css`) while the rest of Home uses container queries on `.home`, so a narrow host such as the help scene keeps the fixed table layout.
- `fs/locking.rs` `plan_lock_dir` hard-codes `/tmp/loom-plan-locks-<uid>` outside tests: the hosted planner and `import_review` cannot run from a stage sandbox, so `scripts/hosted-journeys.sh` (19 journeys, including the new inbox, levels and restart ones) needs a host run ([sandbox limits](planner-rooms-and-reviews-followups.md#not-yet-run-outside-the-sandbox)). Take the lock directory from the runtime directory or an environment variable.

## Proposal: A Contract File Nothing Declares

Two stages of this plan hit the same contract-signal gap ([mistake](../mistakes/planner-hosted-review-delivery.md#a-contract-signal-said-no-scaffold-edits-and-the-new-contract-file-had-no-mod-line)), already recorded in [dispute-guards-delivery](../mistakes/dispute-guards-delivery.md). Proposed: a `loom plan verify` check, and the signal's scaffold derivation, that lists every contract file path of a stage whose parent `mod.rs` has no `#[cfg(test)] mod <name>;` line, so the writer is told which parent to edit before the freeze refuses. A second check could compare a brief's ownership table with `loom map --impact` of an enum or wire type it changes and name the files the table lacks (the `FetchRule` and room post schema cases).
