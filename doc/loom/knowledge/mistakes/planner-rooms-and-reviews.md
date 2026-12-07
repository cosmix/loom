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

**Fix:** `pointer-input.ts` re-measures on layout change; `pointer-receive.ts` stamps samples with a layout epoch and `pointers.tsx` hides the followed person's stale sample for at most `LAYOUT_SETTLE_MS`. A sample measured before the change that arrives after it is still drawn once; closing that needs a layout id on the wire.
