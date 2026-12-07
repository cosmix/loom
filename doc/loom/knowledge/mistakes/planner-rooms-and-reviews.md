# Planner Rooms And Reviews

> Two-mode streams, plan moves, fix lanes, lost timeouts, lazy-boundary tests

## A Second Publish Stream Silenced One Mode

**What happened:** a bridge consumer moved to `subscribe_chat_sessions` stopped hearing anything in solo (solo emits only `Out::Delta`), and leaving `inner.chat` unset in rooms mode blanked every `chat_session_id()` and `chat_snapshot()` reader in hosted mode. No test covered either.

**Why:** the new stream was added for one mode while its consumers serve both.

**Prevention:** when a change adds a second publish stream or a second mode, list every `subscribe_chat`, `chat_session_id` and `chat_snapshot` caller (`loom map --impact`) and give each a test in both modes.

**Fix:** consumers pick the stream by mode ([Chat model](../architecture/planning-session-bridge.md#chat-model)).

## A Plan Move Kept the Old Feature on Its Rows

**What happened:** a plan moved between plan homes kept its `doc_key` but not the row's `feature`, so threads, quotes and summary sentences stayed tied to, or leaked from, the old feature. It took three review rounds.

**Why:** the rename rule was written for `doc_path` only, and each fix covered one stored field.

**Prevention:** when a key survives a move, list every feature-scoped column and every stored text copied from another document, and handle them in one change.

**Fix:** the comments follower rewrites them together (`collab/comments/records/follower.rs`).

## A Move Job Returned Without Compiling Rust

**What happened:** a job that moved the frame-scope arms left one caller of `session_scope` in `hosted/access/frames.rs`, breaking every Rust test build.

**Why:** its brief gave only the web `tsc` check and pointed at a shared file for the rules.

**Prevention:** a brief that moves or renames a function names `cargo build` as its own done condition and asks for an `rg` of every caller.

**Fix:** the caller was updated.

## Codex Lanes Spent Hours on Fix and Verification Work

**What happened:** a stage ran about 5.5 hours with Codex doing bug fixes and verification-side work; the operator said to stop and use opus.

**Why:** the plan's fix chain sent review findings and failing tests to Codex jobs, which compile only and cannot confirm a fix.

**Prevention:** in a Codex-implemented stage, send review findings and failing tests to Claude opus agents; keep Codex for well-specified implementation. The operator's instruction outranks a plan's `LANES` fix chain.

**Fix:** later stages recorded the decision and fixed on Claude.

## A Replacement Criterion Lost Its Timeout

**What happened:** an accepted `dispute-criteria` replacement for an acceptance criterion was a plain string, so the plan's `timeout_secs: 3600` was gone and completion killed the test run at the 300 s default after 11,092 passing tests.

**Why:** the dispute reason never asked to keep the timeout, and a string replacement carries none.

**Prevention:** a replacement for an extended criterion states the original `timeout_secs` in the dispute reason; check the applied criterion before rerunning completion.

**Fix:** a second dispute restored the run.

## A Lazy Boundary Outran findBy Under Load

**What happened:** putting hosted UI behind `React.lazy` broke tests that used synchronous `getBy`, and later one `findByRole` timed out at 1000 ms in the full parallel run while its file passed 5 of 5 alone.

**Why:** the first test in a file pays the dynamic import inside `findBy`'s default window.

**Prevention:** after adding a lazy boundary, `rg` the tests that render through it; await `findBy` and preload the module in `beforeAll` so the window covers only rendering.

**Fix:** the affected tests preload their chunks.

## A Fix Round Ran Module Filters and Missed the Function Limit

**What happened:** a fix added a check inside `insert_message` and grew it to 56 lines; module tests and clippy passed, and only the full criterion run failed `tests/maintainability.rs`.

**Why:** fix workers ran module filters only.

**Prevention:** a brief for a Rust fix worker names `cargo test --test maintainability`. This is a recurrence; the hook proposal is in [code quality and hook debt](../concerns/code-quality-and-hook-debt.md#proposal-run-the-maintainability-test-for-any-file-within-a-few-lines-of-a-size-limit).

**Fix:** the function was split.

## git -C Run Inside a Stage Worktree

**What happened:** a stage session ran `git -C . status`.

**Why:** a habit of scoping git to a directory.

**Prevention:** run plain `git status` from the worktree root; worktree isolation bans `git -C`, `.` included.

**Fix:** none needed; the command only read.

## Logic Probes Cannot Commit in a Scratch Repository

**What happened:** a logic prober's probes that ran `git commit` or `git add`, even in a scratch repository, were blocked by the subagent git hooks.

**Why:** `commit-filter` and `git-add-guard` apply to every subagent command.

**Prevention:** probe commit paths through existing filtered tests or report them unconfirmed. Pure functions are reachable from a scratch crate that depends on `loom` by path, which builds offline in about a minute.

**Fix:** the probe reported the commit paths unconfirmed.

## Follow Compared a Bridge Session Id With a Room Id

**What happened:** a person following another was never taken into the hosted chat the other started, and a follower who clicked the chat in the list had the panel collapsed and the selection cleared, ending on the empty guide.

**Why:** person-follow and Go to were written for solo sessions. The followed tab published `panelSessionAtom`'s id, which for a room becomes the bridge session id after the first session delta; the follower compared it with its own projected id (the room id) and collapsed the panel on a mismatch. Nothing set `selectRoomAtom`, and a list-row click did not count as the follower's own action. No test covered a hosted room id, and the two-browser journeys had never run.

**Prevention:** code that names a chat across browsers names the room (`openChatIdAtom`, `selectRoomAtom`), never the bridge session. A feature that mirrors one person's view on another's screen gets a test with two stores for every place kind, hosted rooms included. A follower selects only a known room (`isKnownRoom`).

**Fix:** `web/src/plan/live/follow.tsx` `applyHostedChat`, `follow-publish.ts`, `follow-input.ts`, `person-actions.ts` `openRoom`, `presence-sender.ts`; tests in `follow.test.tsx` and `person-actions.test.tsx`.

## A Chat's First Message Always Went to Claude

**What happened:** an opening message written to a colleague (`@name what do you think?`) started a Claude turn. The "to Claude" toggle could not prevent it, because it existed only inside an open chat, and the mentioned colleague saw nothing but an inbox count.

**Why:** the product contract defined a chat as a Claude session, so the start path forced the addressed flag, and addressing had two controls (a toggle and `@claude`) with different reach. A mention had no presence in the chat UI itself.

**Prevention:** one way to address Claude, read from the message text on the server (`rooms/address.rs`), with no client flag. A rule that holds inside a chat holds for the message that starts it. An event that calls a person into a place shows where that place is entered (the chat button badge, the list row, the notice), and the inbox is the record of it.

**Fix:** `ChatCommand::Post` lost `to_claude`; `rooms/post.rs` starts an idle chat when the text does not address Claude; the web composer has no toggle; `chat_mentions` in the inbox summary feeds the badge, row and notice.

## A Followed Pointer Was Drawn Against a Layout It Was Not Measured In

**What happened:** when a followed person opened or folded a summary, their pointer jumped on followers' screens, then glided back on the next mouse move.

**Why:** a pointer sample is a fraction of its text block's box. Opening a run changes that box's height; the leader sampled only on pointer move and scroll, so the follower re-laid out the old fractions against the new height.

**Prevention:** a position sent as a fraction of an element is re-measured whenever that element's layout changes, and a receiver that knows its layout changed hides the sample until a fresh one arrives.

**Fix:** `pointer-input.ts` re-measures on layout change; `pointer-receive.ts` stamps samples with a layout epoch and `pointers.tsx` hides the followed person's stale sample for at most `LAYOUT_SETTLE_MS`. A sample measured before the change that arrives after it is still drawn once; closing that needs a layout id on the wire. The wire format later changed from a block fraction to a text position ([the mistake](#a-pointer-was-sent-as-a-fraction-of-a-block-instead-of-a-text-position)); the layout epoch stays for the opening and folding of runs.

## A Pointer Was Sent as a Fraction of a Block Instead of a Text Position

**What happened:** the pointer sample was a fraction of the box of the text block under the mouse, although the spec asked for text positions. Two browsers at different window widths drew the leader's pointer on the wrong word, because the same fraction of a block that wraps differently lands on different text.

**Why:** the first implementation took the block's box as the unit, and the two-browser journey compared the fractions on the wire and the marker's coordinates instead of the word under the pointer, so it passed while the readers saw different places.

**Prevention:** a feature that must look the same across layouts is tested in two layouts against what the reader sees, and the journey asserts the same word under the pointer in both windows.

**Fix:** a mouse sample names the character under the mouse (anchor and text offset) and the mouse's place from that character's top left in hundredths of its line height; a selection names two text positions. `web/src/plan/live/pointer-box.ts`, `pointer-frames.ts`, `pointer-layout.ts`; `loom/src/plan_server/live/presence/pointer.rs`, `live/frame.rs` ([the wire](../architecture/planner-presence-and-people.md#pointer-wire-and-replay)).

## Follow Aligned Only the Top of the View and Ignored Sticky Chrome

**What happened:** a follower whose window was shorter or narrower than the leader's never saw what the leader pointed at.

**Why:** follow sent one anchor, the leader's first visible text, and the follower aligned only the top of its view to it. It ignored its own sticky chrome, which the text scrolls under, and the leader's span and focus line were not in the frame, so a follower whose text wrapped onto more lines had the pointed line below its view.

**Prevention:** a view mirrored onto a different window carries what the leader looks at as a span (first text, last text, the line in focus), and the follower aligns inside its own visible band, clear of its own sticky or fixed chrome. Test it with a follower of another height and width than the leader.

**Fix:** the view frame carries `anchor`, `end` and `focus`; `applyView` aligns below the follower's chrome and moves down only as far as keeps the focus line in view, never past the leader's end ([the rule](../architecture/planner-presence-and-people.md#preferred-tab-and-the-stable-header-mount)). `web/src/plan/live/follow-wire.ts`, `follow-scroll.ts`, `follow-mirror.ts`.

## A Turn's Last Records Landed After Its Stop and the Next Prompt Adopted Them

**What happened:** in a hosted room, Claude's answer to one message was stored and drawn under the next person's question. Records showed the earlier turn holding only its user item, and the later turn holding thinking and text (the answer to the earlier message) before its own user item.

**Why:** Claude Code writes a turn's last assistant records to the transcript after its Stop hook ran. The reader closed the turn on the Stop, the late records opened an implicit turn, and the next prompt adopted that turn.

**Prevention:** never assume a record older than an event was read before it. A race between a hook and the transcript is placed by the records' own stamps, and its tests feed the Stop before the records.

**Fix:** the mapper places a main record stamped no later than the anchor turn's end into that turn, closed or not, and `begin_turn` adopts an implicit turn only when none of its records predates the prompt; the done fence and the room's API-error outcome are re-checked after late records (`loom/src/plan_session/transcript/mod.rs`, `turns.rs`, `bridge/done_fence.rs`; `collab/rooms/deliver.rs`; [the rules](../architecture/planning-session-bridge.md#chat-model)). Deferring the Stop until the transcript caught up was rejected: it needs a transcript position marker (`stop_hook_summary`) with no fallback for `StopFailure`.

## A First-Visit Socket Kept an Empty Name and the Client Showed the Raw Id

**What happened:** on an open planner, a socket opened before the visitor chose a nickname kept an empty name for its whole life, and the client drew the raw `nick:` person id in the name's place.

**Why:** the profile was captured at the WebSocket upgrade and stored on `ConnCtx.person`; a nickname saved later never reached that socket, and the client fell back to the id when a name was blank.

**Prevention:** a value a long-lived connection reads from the store is re-read at use, not captured at connect; an id never stands in for a name on any surface.

**Fix:** `with_current_profile` gives each WebSocket text message the stored profile, a presence `here` re-reads it under the delivery lock, the nickname route calls both `profile_changed` hooks, and blank names are labelled `Unnamed` (`loom/src/plan_server/hosted/admit.rs`, `ws/dispatch.rs`, `live/presence/service.rs`, `records/people.rs`; `web/src/plan/live/person-place.ts`; [lock order](../architecture/planner-hosted-mode.md#identity-gate-and-modes)).
