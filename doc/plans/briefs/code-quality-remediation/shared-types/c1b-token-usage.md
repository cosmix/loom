# shared-types / C1b: one TokenUsage for the planning session and the pressure wire

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`, no test that needs a git fixture, tmux, network or a confined child. Keep production files under 360 lines and functions under 45 (`cargo fmt` reflows).

## Goal

`plan_session::model::TokenCounts` and `plan_server::wire::pressure::TokenTotals` are deleted: both were `crate::tokens::TokenUsage` under another name. The `tokens` module loses its `ClaudeLine` twin of `ClaudeObservation`, and three hand-written RFC 3339 parses call the one parser. Wire shapes and file shapes do not change. A wave-mate (C1a) works on `provider_data/` and `commands/usage/` at the same time; you share no file with it.

## Files owned

- `loom/src/tokens/**`, `loom/src/plan_session/model/**`, `loom/src/plan_stats/**`
- `loom/src/plan_server/wire/pressure.rs`, `loom/src/plan_server/pressure/view.rs`
- `loom/src/plan_session/transcript/usage.rs` (a full edit: step 1)
- Lines only (the `TokenCounts` type name and its `use` line, nothing else) in files no row owns, none of which any other brief lists: `loom/src/plan_session/bridge/team.rs`, `loom/src/plan_session/bridge/tests_team.rs`, `loom/src/plan_session/bridge/team_tests.rs`, `loom/src/plan_server/wire/team.rs`, `loom/src/plan_server/summaries/rebuilds/team/tests.rs`, `loom/src/plan_server/pressure/tests/fake.rs`, `loom/src/plan_server/pressure/tests/duties.rs`, `loom/src/plan_session/transcript/tests.rs`. Repeat this list in your report.

## Read only

`loom/src/plan_server/wire/tests_pressure.rs` and `tests_chat.rs` pin the wire JSON against `web/src/plan/api/fixtures/pressure-run.json` and `chat-snapshot.json`; they must pass untouched. `loom/src/provider_data/claude.rs` holds `ClaudeUsage` (C1a edits it: derives and methods are added). You rely only on what exists today and C1a does not change: `pub(crate) struct ClaudeUsage` with `pub` fields `input`, `cache_creation`, `cache_read`, `output`, `ephemeral_5m`, `ephemeral_1h`, and `claude::parse(&Value) -> (ClaudeUsage, bool)`, `claude::invalid_usage(&Value) -> bool`. Do not edit `provider_data/**`.

## Start from

`tokens::{model::TokenUsage, claude_line::{parse_line, parse_usage, ClaudeObservation, ClaudeLine}, codex_line::parse_token_count}`; `plan_session::model::{TokenCounts, Turn}`; `plan_session::transcript::usage::MessageUsage`; `plan_server::wire::pressure::TokenTotals`; `plan_server::pressure::view::{sum, step_usage}`; `plan_stats::identity::parse_at`; `plan_stats::all_tokens` (`plan_stats/record.rs`).

## Steps

1. `tokens/model.rs`: add `impl From<&ClaudeUsage> for TokenUsage` (`input`, `cache_read`, `output` copy; `cache_creation` becomes `cache_write`; the 5m/1h split is dropped). Use it in `tokens/claude_line.rs::parse_usage` and `plan_session/transcript/usage.rs::MessageUsage::record`; the `total()` fold in `usage.rs` becomes `TokenUsage::add` (`messages: HashMap<String, TokenUsage>`; update that file's tests to `TokenUsage`). If rustc warns `private_interfaces` on the `From` impl, use `pub(crate) fn from_claude(usage: &ClaudeUsage) -> Self` instead and keep the same two call sites.
2. `tokens/claude_line.rs`: delete `ClaudeLine` and `parse_line`. `ClaudeObservation` derives `Debug, Clone, PartialEq, Eq`; its timestamp comes from `crate::utils::parse_rfc3339_utc(text)` (an `Option<DateTime<Utc>>`, so the `let Some(timestamp) = .. else { return ClaudeObservation::Unreadable }` shape stays and `timestamp.with_timezone(&Utc)` becomes `timestamp`). In `tokens/mod.rs` make the module private (`mod claude_line;`), and fix any `pub use` or path that named the deleted items. Port `claude_line_tests.rs`: `parse_line` becomes `parse_observation`, `ClaudeLine::X` becomes `ClaudeObservation::X`, an expected `timestamp: <secs>` becomes the matching `DateTime<Utc>` (keep the sub-second part the input line carries). Keep every test name.
3. `tokens/codex_line.rs::parse_token_count`: `let timestamp = crate::utils::parse_rfc3339_utc(value["timestamp"].as_str()?)?.timestamp();`.
4. `plan_stats/identity.rs`: delete `parse_at`; its callers use `crate::utils::parse_rfc3339_utc` (same signature and strictness).
5. Delete `plan_session::model::TokenCounts`; `Turn.tokens` and the `tokens` field of the `TurnUpdated` variant in `model/mod.rs` become `crate::tokens::TokenUsage`. Rename the type and its `use` in `model/tests.rs`, in `plan_session/transcript/tests.rs` (its `tokens(..)` helper) and in the seven lines-only files listed above. Every `TokenCounts { .. }` literal has the same four fields as `TokenUsage`.
6. Delete `plan_server::wire::pressure::TokenTotals`; `PressureStepView.tokens` is `Option<TokenUsage>`. In `view.rs` delete `sum` and use `crate::plan_stats::all_tokens` (input + cache write + output + cache read, the same sum); `step_usage` starts from `TokenUsage::default()` and folds with `add(&turn.tokens)`.

## Traps

- `TokenUsage` derives `Serialize, Deserialize` like `TokenCounts` did; the JSON keys (`input`, `cache_write`, `cache_read`, `output`) must stay identical. `tests_pressure` and `tests_chat` fail if a key moves.
- `ClaudeObservation::Usage.timestamp` is a `DateTime<Utc>`; `codex_line` keeps its `i64` seconds.
- RFC 3339 strictness is the same in all three converted sites (chrono `parse_from_rfc3339`); a row the old code called `Unreadable` stays `Unreadable`.
- `tokens/` integration tests under `loom/tests/` build lines with their own helper named `claude_line`; it is not the deleted type.
- `provider_data/claude.rs` is C1a's file. If you need a method there, say so in the report instead of adding it.
- In existing tests only the type or function name inside an assertion may change (`TokenCounts` to `TokenUsage`; `ClaudeLine` and `parse_line` to `ClaudeObservation` and `parse_observation`, with the expected timestamp written as the matching `DateTime<Utc>`); every other token of those assertions stays byte for byte. The test-integrity gate flags each such edit, and the main agent files them as expected renames; any other change to an existing assertion is a defect.

## Done when

`rg '\b(TokenCounts|TokenTotals|ClaudeLine)\b' loom/src` finds nothing; `rg 'fn parse_at' loom/src/plan_stats` finds nothing. `tests_pressure` and `tests_chat` pass unchanged once the wave is complete.

## Proof

The three frozen contract files reference items that the wave-1 units create (`ClaudeUsage::resident`, `validation::lower_hex`, `FrontmatterError`), so the lib test target and `--all-targets` do not compile until all three units have landed theirs. Prove your code with:

```bash
cargo check --manifest-path loom/Cargo.toml --lib
```

The test filters below run once the main agent says the wave is complete; do not run them before:

```bash
cargo test --manifest-path loom/Cargo.toml --lib tokens::
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::pressure::
cargo test --manifest-path loom/Cargo.toml --lib plan_session::model
cargo test --manifest-path loom/Cargo.toml --lib plan_session::transcript
```
