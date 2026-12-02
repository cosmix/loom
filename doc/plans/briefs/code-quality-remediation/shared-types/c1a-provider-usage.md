# shared-types / C1a: Claude usage with resident(), the two token defects, ProviderDiagnostics

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`, no test that needs a git fixture, tmux, network or a confined child. Keep production files under 360 lines and functions under 45 (`cargo fmt` reflows).

## Goal

`crate::provider_data::claude::ClaudeUsage` becomes the one parsed Claude request (six counters) and carries `resident()`; the private duplicate in `commands/usage` is deleted. Subagent metrics and the codex usage report stop disagreeing with the parser and the tracker. `ProviderDiagnostics` is generated from one counter list. Wire shapes and file shapes do not change. A wave-mate (C1b) works on `tokens/`, the planning session and the pressure wire at the same time; you share no file with it.

## Files owned

- `loom/src/provider_data/**`
- `loom/src/commands/usage/**`
- `loom/src/commands/subagents/metrics.rs` and `loom/src/commands/subagents/metrics_tests.rs`
- No file outside these. Nothing outside `commands/usage/` imports the types you delete (checked with `rg`).

## Read only

`loom/src/provider_data/claude_contract_tests.rs` (contract `resident-counts-split-cache-creation`, frozen; the contract writer also adds `#[cfg(test)] mod claude_contract_tests;` to `provider_data/mod.rs`: keep that line). `loom/src/commands/usage/cross_surface_tests.rs` uses `crate::tokens::TokenUsage` (a different type, C1b's): do not rename it there.

## Start from

`provider_data::claude::{ClaudeUsage, parse, invalid_usage}`; `commands::usage::transcript_types::{TokenUsage, saturated_counter}`; `commands::usage::{claude_usage::parse, claude_provider::{usage_values, claude_tokens}, stream_types::StreamTokenTotals, codex_tokens::token_vector, provider_types::ProviderDiagnostics, run_evidence::rfc3339_flag, time_range::parse_since_at}`; `commands::subagents::metrics::resident_tokens`.

## Steps

1. Do this step first: the frozen contract file `claude_contract_tests.rs` calls `ClaudeUsage::resident`, so the lib test target compiles only after it exists. `provider_data/claude.rs`: `ClaudeUsage` (today `#[derive(Clone, Copy, Debug, Default)]`, six `u64` fields `input`, `cache_creation`, `cache_read`, `output`, `ephemeral_5m`, `ephemeral_1h`) derives `Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize`; field names unchanged (they are the `Window.usage` JSON keys). Move into this file, bodies and message text unchanged: `saturated_counter` with its `COUNTER_OVERFLOW_REPORTED` static (`pub(crate)`), `resident(&self) -> u64` (`input + cache_creation + cache_read` through `saturated_counter`) and `add(&mut self, other: &ClaudeUsage)` (all six fields through `saturated_counter`). `parse` and `invalid_usage` keep their signatures: `parse(&Value) -> (ClaudeUsage, bool)`.
2. `commands/usage/transcript_types.rs`: delete `TokenUsage`, `saturated_counter` and the static. `Request.usage`, `RequestNormalization.first_usage` and `Transcript::total_usage` use `ClaudeUsage`. In every other file under `commands/usage/` except `cross_surface_tests.rs`, replace the identifier `TokenUsage` with `ClaudeUsage`, drop it from the `transcript::{..}` import lists and add `use crate::provider_data::claude::ClaudeUsage;`. `accounting.rs` imports `saturated_counter` from `provider_data::claude`. Find the files with `rg -n 'TokenUsage' loom/src/commands/usage`.
3. `claude_usage.rs::parse` returns the `ClaudeUsage` from `claude::parse` as is (delete the field-by-field copy).
4. `stream_types.rs`: `StreamTokenTotals::add(&mut self, usage: &ClaudeUsage)` increments `observations` and adds the six fields with `saturating_add`. Serialized names (`cache_write_5m`, `cache_write_1h`) stay. `claude_provider.rs`: delete `usage_values`; call `.add(&first)` and `.add(&request.usage)`; `resident_input_tokens: Some(request.usage.resident())`.
5. Defect, codex cache writes. `codex_tokens.rs::token_vector` reads `cache_write_input_tokens` like `tokens/codex_line.rs` does. `cache_creation_input_tokens` becomes that value (`None` when the field is absent). `fresh_input_tokens` is `input - cached - cache_write` with `checked_sub` (absent write counts 0); an underflow bumps `invalid_cache_relations` exactly as the existing `cached` underflow does. Add `cache_write_input_tokens` to the list in `has_invalid_tokens`. Add a test named `codex_cache_write_is_not_fresh_input` to `codex_provider_tests.rs` beside `direct_record_uses_explicit_vector_and_codex_input_semantics`: build the record with `direct("response-1", 100, 40, 20)`, then set `record["payload"]["usage"]["cache_write_input_tokens"] = json!(10)`; expect fresh 50 and creation `Some(10)` (the helper `direct` takes no cache-write argument; do not change it).
6. `provider_types.rs` (345 lines now): generate `ProviderDiagnostics` and its `merge` from one `macro_rules!` call. The two `StreamTokenTotals` fields sit in the middle of the field list, so the macro takes three lists: `macro_rules! provider_diagnostics { (before: [$($(#[$bm:meta])* $b:ident),* $(,)?], streams: [$s1:ident, $s2:ident], after: [$($(#[$am:meta])* $a:ident),* $(,)?]) => { ... } }`. Call it with the 12 counters from `files_seen` to `stream_changed_fields` as `before`, `stream_first_observed` and `stream_terminal_observed` as `streams`, and the remaining 25 counters (`fallback_duplicate_snapshots` to `selection_unavailable`) as `after`, keeping their doc comments. The struct (all 37 `usize` counters as `pub(crate)` fields, the two stream fields typed `StreamTokenTotals`) and `merge` come from that one call. Counter `merge` uses `+=` as today; the stream fields merge with `.merge`. Derives stay `Debug, Clone, Default, Serialize`; JSON keys are the field names; field order stays exactly as it is today (the stream fields stay between `stream_changed_fields` and `fallback_duplicate_snapshots`).
7. Defect, subagent metrics. `commands/subagents/metrics.rs::resident_tokens`: take `entry.message.usage`, return `None` unless it is an object, else `Some(claude::parse(usage).0.resident())`. Add to `metrics_tests.rs` a test named `peak_resident_tokens_counts_split_cache_creation` whose only cache-creation data is `"cache_creation": {"ephemeral_5m_input_tokens": 100, "ephemeral_1h_input_tokens": 50}` with input 10 and cache read 5: peak is 165.
8. RFC 3339 owner: `crate::utils::parse_rfc3339_utc(&str) -> Option<DateTime<Utc>>` exists today (`utils.rs`; chrono `parse_from_rfc3339`, offset normalised to UTC). It is the one parser. Convert two sites of yours: `run_evidence.rs::rfc3339_flag` validates with `crate::utils::parse_rfc3339_utc(value).ok_or_else(|| anyhow!(..same message..))?;`; `time_range.rs::parse_since_at` replaces `if let Ok(instant) = DateTime::parse_from_rfc3339(spec) { return Ok(instant.with_timezone(&Utc)); }` with `if let Some(instant) = crate::utils::parse_rfc3339_utc(spec) { return Ok(instant); }`. Drop imports this leaves unused.

## Traps

- `ClaudeUsage` and `StreamTokenTotals` serialise under different names; never reuse one for the other. `UsageSummary` in `accounting.rs` has its own hand-written `Serialize`; leave it.
- `ProviderTokenVector`, `TokenVector` (summary cost ledger) and `ReceiptUsage` stay: their names are pinned by `loom/tests/fixtures/token_optimization/comparison/*.json` and persisted files.
- `parse` reconciles the split, and this unit changes none of it: a flat `cache_creation_input_tokens` that is absent or an explicit 0, beside a non-zero split, gives the split sum and the flag `false`; a non-zero flat value that differs from the split sum, or a split whose sum overflows `u64`, keeps the flat value, sets `ephemeral_5m` to it and `ephemeral_1h` to 0, and returns `true`; with no split object the flat value goes to `ephemeral_5m`. The frozen contract `claude-parse-reconciles-the-cache-split` pins these cases. `resident()` must not re-derive any of that.
- Leave `time_range.rs::parse_until` (its `with_context` error text carries the chrono error) and `transcript.rs::timestamp` (`parse::<DateTime<Utc>>()`, a lenient chrono parse that `loom usage` relies on; a stricter parser would reject rows it counts today) alone.
- Do not touch `commands/ask/backend.rs` (a private `ClaudeUsage` with other fields) or `plan_session/permission.rs`.
- The rename of `TokenUsage` to `ClaudeUsage` in existing tests changes only the type name inside each assertion or literal; every other token of those assertions stays byte for byte. The test-integrity gate flags each such edit, and the main agent files them as expected renames; any other change to an existing assertion is a defect.

## Done when

`resident-counts-split-cache-creation` and `claude-parse-reconciles-the-cache-split` compile and pass once the wave is complete (`claude::parse` on input 10, cache read 5, split 100 and 50: `resident()` is 165). `rg '\b(usage_values|saturated_counter)\b' loom/src` finds `saturated_counter` only in `provider_data/claude.rs` and its importers; `rg 'struct TokenUsage' loom/src/commands` finds nothing.

## Proof

The three frozen contract files reference items that the wave-1 units create (`ClaudeUsage::resident`, `validation::lower_hex`, `FrontmatterError`), so the lib test target and `--all-targets` do not compile until all three units have landed theirs. Prove your code with:

```bash
cargo check --manifest-path loom/Cargo.toml --lib
```

The test filters below run once the main agent says the wave is complete; do not run them before:

```bash
cargo test --manifest-path loom/Cargo.toml --lib provider_data::
cargo test --manifest-path loom/Cargo.toml --lib commands::usage::
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::metrics
```
