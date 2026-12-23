# Native Subagents

> Subagent gate, probe, tokens

## The Gate

A native worker may start subagents only when a probe of its provider passed on this installation (`native_worker/subagent_gate.rs`). `launch_decision` puts the answer and, when off, the reason into the invocation's manifest. `native.codex_subagents` and `native.agy_subagents` (user file only, default true) turn a passing provider off and never turn a failing one on. The gate reads them with `user_config::load_reporting`, so a damaged config file reads as off with the reason and starts no probe; `UserConfig::load` would answer with the default, which is on.

Codex off means `-c agents.enabled=false --disable multi_agent --disable multi_agent_v2`, which removes the subagent tools. Agy cannot switch its subagents off, so off means only that loom does not count on them: they may still run, and their tokens are in the unit's total.

## The Probe

The daemon runs one probe per provider and program version in the background beside the first unit it admits (`subagent_probe/background.rs`); `loom subagents probe --provider codex|agy` runs one by hand outside a stage session. It starts one short worker with children enabled and writes `<loom user dir>/native-probes/<provider>.json` (verdict `pass`, `fail` or `not_run`, reasons, children, program version) and a scrubbed capture beside it (`scrub.rs`: ids, paths, e-mail addresses and the user's name, percent-encoded text included). No project's `.loom` is read or written.

Passing needs two direct children seen live at once, each with a start, an end and non-zero token figures of its own, an uncapped provider log and no record attributable to neither the worker nor a reported child. `not_run` (network, quota, login, deadline) says nothing about the provider and is retried after 6 hours. A real unit can void a pass (`audit_unit`), except when the saved record is newer than the unit's manifest, which names no program version. A run without an answer keeps the earlier verdict and its capture.

## Family Record

Children are `Child` events in the worker's journal, folded into `NativeUnitState` (`native_worker/index_children.rs`, `machine/children.rs`; `child_id` and `child_title` clean provider text). A child announced but never seen running is journaled `live: false`; the fold treats a child's first not-live report as not ended, so an end never seen running takes two reports. Codex children run as threads of the worker's own app-server, inside the same boundary.

## Token Readers

`tokens/children.rs` counts a journaled child from its start; a second consumer of `child_threads_in` applies the same thread-id dedup, workers first. Codex usage follows the whole fork chain of `session_meta` rows. `loom usage` tells an unreported Codex child from an agy one by the unit's provider, counts only those inside the report's time range, and names them in a note rather than a silent zero. Every rollout reader in `commands/usage` takes `--codex-root`; `child_tokens` with no root falls back to `~/.codex`. `tokens/accumulate.rs` books each agy row under its own model; see [the token concerns](../concerns/token-accounting-and-proof-defects.md#token-flow-gaps) for what `loom usage` merges.

## Open Gaps

Probe and gate:

- The audit of an agy unit treats a capped provider log as whole. `collect_sessions` takes a `sessionId` key at any depth, so a tool payload with its own can void a passing record.
- A child whose parent the stream did not report counts as the worker's own; check `parentThreadId` for nested children in the first real capture.
- A child announced but never seen running prints as `stopped`.

Usage and waits:

- `agy_provider.rs::per_turn` merges a child's rows of another model within one turn under the first model (the request id is pinned by a contract; add the model to the key and suffix the id only when a turn holds two).
- A child that started before the report's lower edge and worked inside it is dropped without a note (`CountScope`).
- Journals are parsed twice per live pass and four times in `add_stage`; the Codex sessions tree is walked once per stage with children, also when `--provider` excludes Codex.
- A repeated copy of an ancestor `session_meta` marks a rollout conflicting; the archived filter matches `(unit_id, child_id)` without the invocation.
- `wait/native.rs::provider_progress_at` ignores `Throttled` and `Child`, which `state.last_progress_at` counts.

Admission and tests:

- The UTF-8 guard covers the shown brief path only, not `workspace_root`.
- No test checks that `ask_with` passes the canonical scratch directory as the request's cwd.
- `launch_switch_contract_tests.rs` asserts the launch twice and its second message names a removed constructor (frozen file).
