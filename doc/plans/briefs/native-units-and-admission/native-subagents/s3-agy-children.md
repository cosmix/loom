Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s3-agy-children

Lane: agy neon, effort high; common.md rule 13 binds you, about 30 minutes. Starts with s1, s2, s4, s5 and s6. Why: a reducer over Agent Client Protocol drafts no capture shows, with per-call usage that must replace the prompt answer's figure without counting a call twice.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed: every fixture you build from it carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS5, NS7, NS8 and NS9 for agy. A `subagent_update` on the worker's stream journals the child's start and end; a child's failure that the marker table names marks a throttle; per-call `token_usage` of a child session is journaled as that child's `Usage`; per-call usage of the worker's own session replaces the prompt answer's figure for that prompt; at the deadline each live child that advertises cancel is cancelled before the parent. Everything else of a child session is ignored, as at 62beb743c, and an update of an unknown kind is still ignored.

## Files you own

- `loom/src/native_worker/acp/children.rs` (created by the skeleton: fields and the bodies of `on_notification`, `own_calls_counted`, `cancellable_live`)
- `loom/src/native_worker/acp/children_tests.rs` (new; declared in `children.rs` with `#[cfg(test)] #[path = "children_tests.rs"] mod tests;`)

Remove the `Inert: ... replaced by stage native-subagents.` doc line of every body you write: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `acp/mod.rs`, `acp/close.rs`, `acp/answers.rs` (the skeleton's call sites; stage throttle-signals' t3 owns `answers.rs` and `test_support.rs`), `acp/prompts.rs`, `acp/wire.rs`, `acp/test_support.rs`, `machine/children.rs` (`child_id`, `child_title`), the contract file `acp/children_contract_tests.rs`.

## Read first

- `acp/mod.rs::on_frame`: each notification goes to `self.on_notification` (the report text of the oldest slot; only the worker's own session) and then to `self.children.on_notification(&self.session_id, turn, (model, effort), method, params, no_throttle_marker)` (stage `throttle-signals` puts `classify_text` there), whose actions are returned. `turn` is the oldest outstanding slot's turn id (`p<request id>`), `None` when none is outstanding.
- `acp/answers.rs::completion_events`: persists `Usage` from the answer's `usage` unless `self.children.own_calls_counted(turn_id)`.
- `acp/close.rs::on_deadline`: sends `wire::cancel(child)` for each of `cancellable_live()` before the parent's `session/cancel`.
- `acp/wire.rs::PromptUsage` and `usage`: the field names `inputTokens`, `cachedReadTokens`, `cachedWriteTokens`, `outputTokens`, `thoughtTokens`.

## Claims (ACP RFDs "subagents" and "token-usage", read 2026-12-20; constructed)

- `session/update` with outer `params.sessionId` the parent and `update.sessionUpdate` `"subagent_update"`: `update.sessionId` the child (required), `title`, `description`, `capabilities.cancel` (a non-null object: the child may be cancelled with `session/cancel` on its id), `state` `{ "state": "running" | "requires_action" | "unknown" | "idle", "stopReason": ..., "error": { "code": n, "message": s } }`; nullable fields may be `null` to clear. A failure is `idle` with `stopReason` `"error"`.
- `session/update` with `update.sessionUpdate` `"token_usage"`, once per model call, on the session that made it (a child's calls on the child's `sessionId`, never repeated on the parent): `model` optional and nullable, `usage.totalTokens` required, `inputTokens`, `outputTokens`, `cachedReadTokens`, `cachedWriteTokens`, `thoughtTokens` optional.

## The change (`children.rs`)

`Children { known: BTreeMap<String, Child>, own_counted: BTreeSet<String> }`, `Child { live: bool, title: Option<String>, cancel: bool }`. `on_notification`: nothing unless `method == "session/update"` and `parent` is non-empty.

1. `params.sessionId == parent` and `sessionUpdate == "subagent_update"`: child id `update.sessionId` through `child_id` (absent, `null`, invalid, or equal to `parent`: nothing). Title: `child_title` of `title`, else of `description` (each a string; `null` or absent skipped). `live`: `state.state` `running`, `requires_action` or `unknown` → true; `idle` → false; `state` absent or `null` → true for a new child, unchanged for a known one. `cancel`: `capabilities.cancel` is an object (absent or `null`: false; a later update without `capabilities` keeps the earlier value). When `idle` with `stopReason` `"error"`: `code` = `state.error.code` as text when a number, `message` = `state.error.message` when a string; when either is present and `classify(code, message.unwrap_or(""))`: `Persist(Throttled { will_retry: false })` first. Then persist `Child { id, title, live }` when the child is new, its `live` changed, or a title became known.
2. `sessionUpdate == "token_usage"` with `params.sessionId` the parent or a known child: `usage.totalTokens` must be a number, else nothing. Parts: each a number, else 0 (`null` and absent alike). When the parts sum below `totalTokens`, the difference is added to `input` (`totalTokens` is the only required count; documented in a comment). Persist `Usage { turn_id: turn.unwrap_or("idle"), model: update.model when a string else lane.0, effort: lane.1, input, cache_read, cache_write, output, thought, child }` with `child` `Some(id)` for a child and `None` for the parent; for the parent also insert `turn` into `own_counted`.
3. Anything else (another `sessionUpdate`, a child session's text, plans, tool calls, an unknown session): nothing.

`own_calls_counted(turn)`: `own_counted.contains(turn)`. `cancellable_live()`: ids of live children with `cancel`, in id order.

## Tests (`children_tests.rs`; fake classifier matching "exhausted" or code "429")

- `a_subagent_update_journals_the_child`: running, title "Test investigator", `capabilities.cancel: {}` → `[Child{sess_child_1, Some("Test investigator"), true}]`; repeated → `[]`; `idle` `end_turn` → `[Child{.., false}]`.
- `title_forms`: title `null` with description "Investigates" → title from the description; both absent → `None`; title with a newline and 300 bytes → cleaned, cut at 120.
- `state_forms`: `state` absent and `state: null` on a new child → live; on a known idle child → no event.
- `a_throttled_child_failure_marks_first`: idle, `stopReason` error, `error: {code: 429, message: "x"}` → `[Throttled{false}, Child{false}]`; `error: null` → `[Child{false}]`; `message: "Resource has been exhausted"` with `code` absent → marked.
- `child_usage_is_the_childs`: `token_usage` on a known child, all parts present → one `Usage` with `child: Some`; `cachedReadTokens: null` and absent → 0; `totalTokens` 100 with parts 60 → input gains 40; `totalTokens` absent or `null` → nothing.
- `own_usage_replaces_the_answer`: `token_usage` on the parent during turn p4 → `Usage{child: None, turn_id: "p4"}` and `own_calls_counted("p4")`.
- `unknown_kinds_and_sessions_are_ignored`: `plan`, `usage_update`, `future_kind`, a child session's `agent_message_chunk`, a `token_usage` of an unknown session → `[]`.
- `cancellable_live_lists_only_cancellable_live_children`.

Through `AcpMachine` (`super::super::test_support::*`, config with `subagents: false` is fine): `a_childs_text_never_reaches_the_report` (child chunk, parent chunk, `ok(TASK_PROMPT, end_turn())` → report is the parent text); `one_usage_per_prompt_when_own_calls_reported` (parent `token_usage` during p4, then `ok(TASK_PROMPT, end_turn())` → exactly one `Usage` for p4, the per-call one); `the_deadline_cancels_children_first` (a cancellable live child, `Input::Deadline` → the first `session/cancel` names the child, the second `s-1`).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp
rustfmt --edition 2021 --check loom/src/native_worker/acp/children.rs loom/src/native_worker/acp/children_tests.rs
```

Drive a failure through `Children` with the fake: the reducer passes the inert `no_throttle_marker` in your worktree.

## Traps

- `acp/tests.rs::updates_for_another_session_are_dropped` must keep passing.
- Never count the answer's `usage` and the parent's per-call rows for one prompt.
- A child's per-call rows are never repeated on the parent (claim); if both appear, the probe shows it.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +140); sentences made false: none.
