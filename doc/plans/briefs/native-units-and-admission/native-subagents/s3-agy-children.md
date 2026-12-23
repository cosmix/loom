Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s3-agy-children

Lane: agy neon, effort high; common.md rule 13 binds you, about 30 minutes. Starts with s1, s2, s4, s5 and s6. Why: a reducer over Agent Client Protocol drafts no capture shows, with per-call usage that must replace the prompt answer's figure without counting a call twice.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS5, NS7, NS8 and NS9 for agy. A `subagent_update` on the worker's stream journals the child's start and end; a child's failure that the marker table names marks a throttle; per-call `token_usage` of a child session is journaled as that child's `Usage`; per-call usage of the worker's own session counts a turn once, instead of the turn's usage snapshots and the prompt answer's figure, unless a snapshot was journaled first; at the deadline each live child that advertises cancel is cancelled before the parent. Everything else of a child session is ignored, as at 62beb743c, and an update of an unknown kind is still ignored.

## Files you own

- `loom/src/native_worker/acp/children.rs` (created by the skeleton: fields and the bodies of `on_notification`, `own_calls_counted`, `cancellable_live`)
- `loom/src/native_worker/acp/children_tests.rs` (new; declared in `children.rs` with `#[cfg(test)] #[path = "children_tests.rs"] mod tests;`)

Remove the `Inert: ... replaced by stage native-subagents.` doc line of every body you write: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `acp/mod.rs`, `acp/close.rs`, `acp/answers.rs` (the skeleton's call sites; stage throttle-signals' t3 owns `answers.rs` and `test_support.rs`), `acp/prompts.rs`, `acp/wire.rs`, `acp/test_support.rs`, `machine/children.rs` (`child_id`, `child_title`), the contract file `acp/children_contract_tests.rs`.

## Read first

- `acp/mod.rs::on_frame`: each notification goes to `self.on_notification` (`acp/prompts.rs`: the report text of the oldest slot and its `usage_update` snapshots, journaled as `Usage` deltas; only the worker's own session) and then to `self.children.on_notification(&self.session_id, turn, (model, effort), method, params, no_throttle_marker)` (stage `throttle-signals` puts `classify_text` there), whose actions are appended to the first call's. `turn` is the oldest outstanding slot's turn id (`p<request id>`) with a flag, true when a usage snapshot of that turn is journaled already; `None` when none is outstanding.
- `acp/answers.rs::completion_events`: persists, from the answer's `usage`, what it adds to the turn's `usage_update` snapshots (`slot.usage`), unless `self.children.own_calls_counted(&slot.turn_id)`. `acp/prompts.rs` drops a snapshot of a turn for which `own_calls_counted` is true. Both calls are the skeleton's; the surface, section 9, "One source per turn", states the rule: the form that reports first owns the turn.
- `acp/close.rs::on_deadline`: sends `wire::cancel(child)` for each of `cancellable_live()` before the parent's `session/cancel`.
- `acp/wire.rs::PromptUsage` and `usage`: the field names `inputTokens`, `cachedReadTokens`, `cachedWriteTokens`, `outputTokens`, `thoughtTokens`.

## What agy 1.6.2 does (read 2026-12-23, no prompt sent)

It sends none of the forms below: its `initialize` answer names no subagent capability and is the same with and without loom's opt-in, and the program holds neither `subagent_update` nor `token_usage`. Its workers can start subagents all the same; the prompt's answer then comes after they end and states one combined usage. So with 1.6.2 every body you write returns nothing, and the unit's total comes from the snapshots and the answer as at the stage base. The reducer serves a later version.

## Claims (ACP RFDs "subagents" and "token-usage", read 2026-12-20; constructed)

- `session/update` with outer `params.sessionId` the immediate parent (the worker's session, or a child's for a subagent that child started) and `update.sessionUpdate` `"subagent_update"`: `update.sessionId` the child (required), `title`, `description`, `capabilities.cancel` (a non-null object: the child may be cancelled with `session/cancel` on its id), `state` `{ "state": "running" | "requires_action" | "unknown" | "idle", "stopReason": ..., "error": { "code": n, "message": s } }`; nullable fields may be `null` to clear. A failure is `idle` with `stopReason` `"error"`.
- `session/update` with `update.sessionUpdate` `"token_usage"`, once per model call, on the session that made it (a child's calls on the child's `sessionId`, never repeated on the parent): `model` optional and nullable, `usage.totalTokens` required, `inputTokens`, `outputTokens`, `cachedReadTokens`, `cachedWriteTokens`, `thoughtTokens` optional and nullable. The counts nest: `totalTokens` is input plus output, `inputTokens` includes both cache counts, `outputTokens` includes the thoughts. That is another form than the `usage` of agy's prompt answer and snapshots, whose `inputTokens` leaves the cache counts out (`totalTokens` there is their sum; `acp/tests_usage.rs`), and which stays read as at the stage base.
- Cancelling a child also cancels the descendants it waits on, and no others.

## The change (`children.rs`)

`Children { known: BTreeMap<String, Child>, own_counted: BTreeSet<String> }`, `Child { live: bool, title: Option<String>, parent: Option<String>, cancel: bool }`. `on_notification`: nothing unless `method == "session/update"` and `parent` is non-empty.

1. `sessionUpdate == "subagent_update"` with `params.sessionId` the worker's session (`parent`) or a known child: child id `update.sessionId` through `child_id` (absent, `null`, invalid, or equal to `parent` or to the outer id: nothing). The journalled `parent` is the outer id when it is a known child, else `None`; it is kept from the first update. Title: `child_title` of `title`, else of `description` (each a string; `null` or absent skipped). `live`: `state.state` `running`, `requires_action` or `unknown` → true; `idle` → false; `state` absent or `null` → true for a new child, unchanged for a known one. `cancel`: `capabilities.cancel` is an object (absent or `null`: false; a later update without `capabilities` keeps the earlier value). When `idle` with `stopReason` `"error"`: `code` = `state.error.code` as text when a number, `message` = `state.error.message` when a string; when either is present and `classify(code, message.unwrap_or(""))`: `Persist(Throttled { will_retry: false })` first. Then persist `Child { id, title, parent, live }` when the child is new, its `live` changed, or a title became known.
2. `sessionUpdate == "token_usage"` with `params.sessionId` the parent or a known child: `usage.totalTokens` must be a number, else nothing. loom's `Usage` holds disjoint counts, so a private pure `disjoint(usage: &Value) -> Option<PromptUsage>` takes them apart, from the total down, each part a number or missing (`null` and absent alike): `output` = `outputTokens`, else `totalTokens - inputTokens` when that is given, else 0, at most the total; `cache_read` = `cachedReadTokens` or 0, at most what is left; `cache_write` = `cachedWriteTokens` or 0, at most what is left; `input` = the rest. So input, cache read, cache write and output always sum to `totalTokens`, whatever the agent leaves out. `thought` = `thoughtTokens` or 0, at most `output` (it is part of `output`, never added). For the parent, when the flag of `turn` is true: nothing (the turn's snapshots are journaled, are cumulative and cover the call). Persist `Usage { turn_id: <the turn's id, or "idle" when `turn` is None>, model: update.model when a string else lane.0, effort: lane.1, input, cache_read, cache_write, output, thought, child }` with `child` `Some(id)` for a child and `None` for the parent; for the parent also insert the turn's id into `own_counted` when there is one.
3. Anything else (another `sessionUpdate`, a child session's text, plans, tool calls, an unknown session): nothing.

`own_calls_counted(turn)`: `own_counted.contains(turn)`. `cancellable_live()`: ids of live children with `cancel`, a descendant before the child that started it (deepest first, then id order), so that no cancel of a parent hides one loom still has to send.

## Tests (`children_tests.rs`; fake classifier matching "exhausted" or code "429")

- `a_subagent_update_journals_the_child`: running, title "Test investigator", `capabilities.cancel: {}` → `[Child{sess_child_1, Some("Test investigator"), parent None, live true}]`; repeated → `[]`; `idle` `end_turn` → `[Child{.., false}]`.
- `title_forms`: title `null` with description "Investigates" → title from the description; both absent → `None`; title with a newline and 300 bytes → cleaned, cut at 120.
- `state_forms`: `state` absent and `state: null` on a new child → live; on a known idle child → no event.
- `a_throttled_child_failure_marks_first`: idle, `stopReason` error, `error: {code: 429, message: "x"}` → `[Throttled{false}, Child{false}]`; `error: null` → `[Child{false}]`; `message: "Resource has been exhausted"` with `code` absent → marked.
- `child_usage_is_the_childs`: `token_usage` on a known child, → one `Usage` with `child: Some`; `totalTokens` absent or `null` → nothing.
- `inclusive_counts_are_taken_apart`: total 21000, input 18000, cached read 12000, output 3000, thought 500 → input 6000, cache read 12000, cache write 0, output 3000, thought 500; with `cachedReadTokens` `null` and absent → input 18000; only `totalTokens` 100 → input 100; total 100 and input 60 without output → output 40; parts larger than the total never make the four counts sum above it. Rejects adding the cache counts to an input that holds them.
- `a_nested_child_is_journaled_and_counted`: a running update for c1 on the worker's stream, then one for c2 with the outer id c1 → `Child{c2, parent Some(c1), live true}`; a `token_usage` on c2 → one `Usage` with child c2 and none for c1 or the worker; an update for c3 on an unknown session → `[]`.
- `own_usage_replaces_the_answer`: `token_usage` on the parent during turn p4 → `Usage{child: None, turn_id: "p4"}` and `own_calls_counted("p4")`.
- `own_usage_after_a_snapshot_counts_nothing`: `token_usage` on the parent with `turn` `Some(("p4", true))` → `[]` and `own_calls_counted("p4")` false; a child's row on the same turn still counts.
- `unknown_kinds_and_sessions_are_ignored`: `plan`, `usage_update`, `future_kind`, a child session's `agent_message_chunk`, a `token_usage` of an unknown session → `[]`.
- `cancellable_live_lists_only_cancellable_live_children`: also, with c1 and its child c2 both cancellable and live, c2 comes first.

Through `AcpMachine` (`super::super::test_support::*`, config with `subagents: false` is fine): `a_childs_text_never_reaches_the_report` (child chunk, parent chunk, `ok(TASK_PROMPT, end_turn())` → report is the parent text); `one_usage_per_prompt_when_own_calls_reported` (parent `token_usage` during p4, then `ok(TASK_PROMPT, end_turn())` → exactly one `Usage` for p4, the per-call one); `each_turn_is_counted_from_one_source` (the `usage_update` frame of `acp/tests_usage.rs` with input 100 and a parent `token_usage` of input 100, in both orders, then the answer with input 100: the `Usage` rows of p4 without a child sum to 100 in both; rejects a second count of the same calls); `the_deadline_cancels_children_first` (a cancellable live child with a cancellable live child of its own, `Input::Deadline` → `session/cancel` for the inner child, the outer child, then `s-1`).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp
rustfmt --edition 2021 --check loom/src/native_worker/acp/children.rs loom/src/native_worker/acp/children_tests.rs
```

Drive a failure through `Children` with the fake: the reducer passes the inert `no_throttle_marker` in your worktree.

## Traps

- `acp/tests.rs::updates_for_another_session_are_dropped` must keep passing.
- Never count one prompt from two of its three sources: the parent's per-call rows, the `usage_update` snapshots (`acp/prompts.rs`, `acp/tests_usage.rs`) and the answer's `usage`; see "Read first". The answer tops up snapshots, as at the stage base.
- A child's per-call rows are never repeated on the parent (claim); if both appear, the probe shows it.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +165); sentences made false: none.
