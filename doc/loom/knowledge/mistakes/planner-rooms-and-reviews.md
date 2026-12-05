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
