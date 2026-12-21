# Planner Hosted Review Delivery

> Hosted review: grant errors, scaffold gaps, brief ownership, jsdom

## An error from one grant was propagated as the answer to all grants

**What happened:** `check_upload_access` (`plan_server/uploads/mod.rs`) propagated `SessionAccess::running`'s `Err(NotFound)` with `?`. `running` answers `NotFound` whenever a live session is a room or one the person cannot operate and none is selected, so while any room session ran, every editor's upload got 404 "No feature here." Integration verify found it again for a non-room session the person cannot address.

**Why:** the function was written as the only gate; it is one grant among several (running session, may create, editor on a feature), and an error from one grant read as the verdict.

**Prevention:** a caller that treats an access helper as one grant among several matches `Ok(Some(_))` and lets every other answer fall through to the next grant. Probe the check with a room session running beside an editor before trusting it.

**Fix:** `check_upload_access` falls to the role checks unless a running session grants; an upload is owned by its uploader and resolves only for them, so the fall-through grants nothing more.

## A contract signal said no scaffold edits and the new contract file had no `mod` line

**What happened:** two contract stages (findings-and-fetch, presence) were told "No scaffold edits: every contract file is already collected", yet the writer-chosen contract files (`plan_server/trace`, `plan_session`, `hosted`, `live/presence`) were not declared by any `#[cfg(test)] mod`, and the freeze refused until the writer added the lines.

**Why:** the signal derived no scaffold for tests the writer chose itself, the cause already recorded in [dispute-guards-delivery](dispute-guards-delivery.md). Two stages in one plan hit it, so it is systemic.

**Prevention:** a contract writer adds the `#[cfg(test)] mod <file>;` line to the parent module and says so in its memory; a brief that expects a new contract file under an existing module names the parent `mod.rs` in the owner's files. The proposed `loom plan verify` check is in [planner hosted review follow-ups](../concerns/planner-hosted-review-followups.md#proposal-a-contract-file-nothing-declares).

## A brief left out the enum or wire-schema file the change had to touch

**What happened:** a codex worker briefed to add `FetchRule::Only` was given `web_fetch.rs` and `bridge/fetches.rs` but not `plan_session/model/mod.rs`, where the enum lives, and stopped with no work. Separately the frozen web contract `room_composer_sends_dropped_file` could not pass because the room post command's schema (`web/src/plan/api/schema-rooms.ts`) and its Rust twin (`wire/chat.rs`) accepted documents only, and no worker owned either file.

**Why:** the brief named the files the author expected to change, not the types and wire pairs the change flows through.

**Prevention:** when a brief adds an enum variant, list the enum's file and every consumer (bridge `rule_answer`, web schema) in the ownership table; when it changes what a command carries, list both the Rust wire type and the web schema.

## A frozen contract assumed an access state the model cannot produce

**What happened:** the presence contract `test_follow_move_without_access_ends_follow_and_names_no_feature` assumed a person without a grant on `beta` lacks `SeePresence` there. Hosted access gives every signed-in person Viewer on every visible feature and Viewer permits `SeePresence`, so a faithful check sends `FollowMoved` naming `beta`.

**Why:** the contract was written from the product text, never run against the access table (`hosted/access/enforce.rs`, `table.rs`).

**Prevention:** a contract about a denial names the state that produces the denial in this access model (here a feature that is not visible, the path `require_id` takes) and drives it against a real hosted server. Check `role_of` for the case before freezing it.

**Fix:** the test drives a server whose project has only `alpha` and denies `beta` as not visible; no production seam was added.

## A fix changed a grant or a name that older tests pin outside the fix's file table

**What happened:** dropping the shared upload-store read grant flipped `tests/plan_session_sandbox_contracts.rs`, `tests/plan_session_confinement.rs` and the macOS profile in `tests/planning_summary_seatbelt.rs`; the upload access fix turned a 404 into a 200 in `plan_server/tests/hosted_reads.rs`; naming the account trigger `<name>, Account menu` broke frozen exact-name lookups in `members.contracts.test.tsx` and `nickname-dialog.test.tsx`.

**Why:** the fix briefs listed the source files and not the tests that pinned the old behaviour.

**Prevention:** before briefing a fix, `rg` the old literal (a path, a grant, an accessible name) across tests and journeys and list every hit in the owner's files; a frozen contract that cannot follow gets a dispute, not a weakened assertion. After a 404 becomes a 200, assert the role that must still be refused (a viewer 403).

## A final re-review brief echoed a scope

**What happened:** the round-4 reviewer was asked to echo `scope` for a follow-up re-review of the changed files, so the round was recorded as scoped and did not satisfy the review gate.

**Why:** the scoped-review option was mistaken for a re-review of changed files.

**Prevention:** a final re-review brief omits the scope field.

## A test passed because git failed

**What happened:** the chat test `Fixture` roots (`plan_server/chat/tests.rs` `fixture_root`) are not git repositories, so any `held_by_head` check read "not committed" by git failure and a test of "an uncommitted draft stays" passed for the wrong reason. The contract `uncommitted-draft-stays` also passed on the old code until it carried a control draft that must land.

**Why:** an absent repository and an uncommitted file give the same answer to a check that reads any git failure as "no".

**Prevention:** a test of a git-backed rule initialises a repository (`landed_contract_tests.rs` `repository()`) and carries a control case that must flip, so it is red for the missing rule. The rule itself reports an unrunnable git as an error ([the committed guard](../architecture/planner-drafts-and-uploads-hardening.md#committed-guard)).

## jsdom tests stayed green over clipping, container positioning and a dropped CSS import

**What happened:** the room mention list was a sliver because `.chat-composer-box` clips overflow; a `position: fixed` child inside a `container-type` ancestor was placed against the container; and `presence.css`, which holds the `--live-colour-N` palette, was imported only by `presence-bar.tsx`, so a refactor dropping that import left every ring colourless with no test failing.

**Why:** jsdom loads no stylesheets and does no layout.

**Prevention:** anything that floats out of a clipped box is `position: fixed` and measured, or portaled; never wrap a fixed child in a size container (the Attach word's container query sits on `.chat-room-tools`); a stylesheet that defines tokens is imported by the component that consumes them. Render such a change in a real browser (integration verify) and say so when it cannot run in the stage sandbox.

## A live region mounted with its text was never announced, and one mounted outside its bar hid the bar

**What happened:** the Standalone and findings selection counts mounted their `aria-live` element together with the text, so the first "1 selected" was not announced; adding a live element outside `.findings-bar` made Radix's `aria-hidden` handling hide the bar itself while a dialog was open, so its accessible name vanished in tests.

**Why:** assistive technology announces changes to a region that already exists, and a modal's `aria-hidden` pass hides every sibling of the portaled dialog.

**Prevention:** keep one sr-only polite region mounted outside the conditional branch and let the visible count be plain text; find the bar in a dialog test by its label attribute, since the modal hides it by design.

## A latest-wins queue keyed by class let a withdrawn token steal a newer entry

**What happened:** `ws/binary.rs` keyed the pointer queue by `(slot, class)`, so a `gone` replacing a queued caret was delivered before a later-queued selection from the same sender, and a queued token whose entry was withdrawn took over a newer entry inserted after.

**Why:** the token named a key, not an entry, and coalescing across classes did not retire the sender's queued selection.

**Prevention:** a queued token carries an identity (`newest()` matches the token), and a `gone` retires every queued entry of that sender on the page.

## A decision or a memory disagreed with the tree

**What happened:** three earlier-stage decisions were wrong about the final tree when help-and-docs folded them into the docs: the standalone Move bar casts no shadow, the hosted chat guide has no "Start a chat" pill, and the people ring is 2px plus 2px gap at every size. A memory also named the sr-only Home heading "Features" while the tree says "Feature cards".

**Why:** a decision records intent at one moment; a later fix changed the build and nobody revised the record.

**Prevention:** documentation and knowledge follow the tree: open the file before copying a decision into DESIGN.md, a spec or a knowledge page.

## Scratch tooling matched its own command line or a source directory

**What happened:** `pkill -f 'vite --port N'` inside a Bash command killed the shell, whose command line matched; `rsync --exclude=target` for a scratch probe also dropped `loom/src/commands/target/`, a source module.

**Why:** an unanchored match pattern covers more than the target.

**Prevention:** stop a server with `VP=$!; kill $VP`; anchor a copy's excludes (`--exclude=/loom/target`).

## Two Concurrent Suggestion Accepts Both Asked to Confirm an Unchanged Passage

**What happened:** `test_accept_two_deciders_apply_only_once` failed once in CI: both concurrent accepts returned `ConfirmChanged` with identical before and after text, so nothing was applied.

**Why:** `claim` in `collab/comments/suggest.rs` compared the whole `AnchorRow` to decide the passage was unchanged. The anchor follower worker pins unversioned anchors on its own schedule, changing only `anchor_version` from NULL to a version, so an accept whose read and claim straddled the pin took the harmless pin for a moved passage.

**Prevention:** an optimistic-concurrency guard compares only the fields whose change invalidates the operation; before using `!=` on a row as a guard, list every background writer of that row and decide for each whether its write conflicts.

**Fix:** `passage::same_passage` treats a NULL-to-version pin with identical offsets and placement as the same passage; `claim` uses it. Regressions: the concurrent race test and `test_claim_treats_only_a_version_pin_as_the_same_passage`.
