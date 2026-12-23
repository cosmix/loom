Read `doc/plans/briefs/native-units-and-admission/common.md`, `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` and `doc/plans/briefs/native-units-and-admission/admission/skeleton-surface.md` first.

# admission / b1-budget-routing

Lane: agy helium, effort high; common.md rule 13 binds you. About 20 minutes. Wave 2: starts when p1-pressure returns (`budget.rs` then calls `quota::pressure::fresh`), beside pl1-placement.

Every statement about the repository below was read at commit 3d7d3271f, before `PLAN-agy-support` and plans 1 to 3 merged and before the skeleton stages. Read each file of the code map again at the stage base before editing, and anchor every edit by symbol name or by a sentinel phrase found with `rg -F`, never by a line number. If the tree at the stage base contradicts this brief or `common.md`, stop and report; change nothing on your own.

## Goal

Items AD3 and AD5 of `common.md`. The `## Model Budget` signal section loses its `Routing:` line: the seven routing constants, `routing_line` and the routing branch of `format_model_budget_section` are deleted with the tests that pin them. The section keeps one line per provider with a fresh reading. `budget.rs` reads freshness from `crate::quota::pressure` (worker p1) and keeps no pressure logic of its own. Rule 2 of `common.md` names this deletion as the one doctrine-text exception this stage owns.

## Files you own

- `loom/src/orchestrator/signals/format/budget.rs`
- `loom/src/orchestrator/signals/format/budget_tests.rs`
- `loom/src/orchestrator/signals/format/budget/contract_tests.rs`
- `loom/src/orchestrator/signals/budget_contract_tests.rs`

## Read first (at 3d7d3271f; read again at the stage base)

- `budget.rs` (137 lines): `QUOTA_PRESSURE_PERCENT`, `PRESSURE_MIN_SECS_TO_RESET` (both `pub(crate)`, read only inside this file), the seven constants `CLAUDE_ROUTING`, `CODEX_ROUTING`, `BOTH_ROUTING`, `AGY_ROUTING`, `CLAUDE_ROUTING_AGY`, `CODEX_ROUTING_AGY`, `BOTH_ROUTING_AGY`, `fn fresh`, `fn under_pressure`, `fn format_window`, `fn append_provider`, `fn routing_line` with its doc comment, `format_model_budget_section`, `current_model_budget`, `push_model_budget`, and the two test declarations at the end.
- `loom/src/quota/pressure.rs` (worker p1): `pub fn fresh(provider: Option<&ProviderQuota>, now: i64) -> Option<&ProviderQuota>`, same behaviour as `budget.rs::fresh`.
- The three test files above, whole.
- Consumers, which keep working unchanged: `current_model_budget` (`signals/generate/context.rs`, `commands/usage/quota.rs` through the re-export in `signals/mod.rs`), `push_model_budget` (`signals/format/sections/dynamic.rs`, `signals/recovery_format.rs`). Their signatures do not change.
- Placement pins that need no edit: `signals/tests_model_budget.rs` asserts only where the section sits and that an agy line appears; `signals/format/sections_contract_tests.rs` hashes a hand-written `model_budget` string (`"## Model Budget\n\n- opus: 40% left"`), never the formatter's output. Neither changes; run both to confirm.

## The change

1. `budget.rs`:
   - Delete `QUOTA_PRESSURE_PERCENT` and `PRESSURE_MIN_SECS_TO_RESET` (they live in `quota::pressure` now), the seven routing constants, `fn fresh` with its doc comment, `fn under_pressure`, and `fn routing_line` with its doc comment.
   - In `format_model_budget_section`, delete the `let routing = routing_line(..);` statement and the `if let Some(routing) = routing { .. }` block. Call `pressure::fresh` for the three readings. The function then builds the heading and the three `append_provider` lines and returns `Some(out.trim_end_matches('\n').to_string())`, as before.
   - Imports: `use crate::quota::{self, pressure, ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind};`; drop any name the compiler reports unused.
   - Add one doc comment line above `format_model_budget_section`: "The `## Model Budget` section: one line per provider with a fresh reading, or None when no provider has one."
   - The file falls from 137 lines to about 63.
2. `budget_tests.rs` (module `orchestrator::signals::format::budget::tests`):
   - Keep: `missing_stale_and_failed_readings_are_omitted`, `windows_are_ordered_and_reset_times_render_correctly`, `fresh_provider_without_windows_counts_as_no_reading`, `agy_line_follows_codex_with_the_same_reset_text`, `an_agy_reading_alone_gives_a_section`.
   - Edit `a_stale_or_failed_agy_reading_is_left_out`: replace `assert_eq!(got.lines().last(), Some(CLAUDE_ROUTING));` with `assert_eq!(got.lines().last(), Some("Codex: 7d 40% used."));`.
   - Delete: `claude_pressure_depends_on_percent_and_reset_boundaries` (its table moved to `quota::pressure::tests`), `codex_and_both_providers_have_distinct_routing`, the helper `assert_single_decision`, `claude_pressure_with_fresh_agy_gives_one_routing_decision`, `codex_pressure_with_fresh_agy_gives_one_routing_decision`, `both_pressure_with_fresh_agy_gives_one_routing_decision`, `agy_pressure_with_healthy_others_routes_to_codex_or_claude`, `agy_room_with_no_other_pressure_adds_no_routing`.
   - Add `a_pressed_provider_adds_no_routing_line`: for each of the eight combinations of 80.0 and 40.0 for Claude, Codex and agy (`snap`), the section holds no `"Routing:"`, has exactly five lines (heading, blank, three providers) and its last line starts with `"Agy:"`. Rejects a formatter that still appends a routing line under any pressure.
3. `budget/contract_tests.rs` (module `orchestrator::signals::format::budget::contract_tests`):
   - Replace the module doc with: "Contracts for agy in the `## Model Budget` section: without a fresh agy reading the section holds the Claude and Codex lines only; a fresh agy reading adds its line last. No pressure combination prints a routing line."
   - Delete the seven routing constants.
   - Rename `agy_absent_keeps_routing` to `agy_absent_keeps_the_provider_lines`: the cases become the four (claude, codex) pairs without a third column, and `expected` is exactly `"## Model Budget\n\nClaude: 5h {claude:.0}% used.\nCodex: 7d {codex:.0}% used."` for each, with agy absent and with the stale agy reading.
   - Rename `agy_pressure_routes_away` to `agy_line_comes_last`: assert the last line is `"Agy: 5h 80% used."`; keep the `alone` assertion as it stands.
   - Delete `claude_pressure_offers_agy` and `agy_multi_pressure_names_providers`.
   - Add `no_pressure_combination_prints_a_routing_line`: for each of the eight combinations of 80.0 and 40.0 with `fresh_agy`, no line starts with `"Routing:"` and the section has five lines.
4. `signals/budget_contract_tests.rs` (module `orchestrator::signals::budget_contract_tests`):
   - Module doc: "Contracts for the `## Model Budget` signal section: stale or failed quota readings are never printed as current, and a pressed provider prints its usage and no routing line."
   - Keep `stale_or_failed_readings_are_not_printed_as_current`.
   - Replace `pressure_needs_a_window_that_does_not_reset_soon` with `a_pressed_window_prints_its_usage_and_no_routing`: the `pressed(172_800)` snapshot gives a section that contains `"Claude: 7d 80% used, resets in 2d0h."` and no `"Routing:"`. The pressure rule itself is pinned by `quota::pressure`'s tests and contract.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::budget
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::budget_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_model_budget
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::sections_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::usage::quota::tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/format/budget.rs loom/src/orchestrator/signals/format/budget_tests.rs loom/src/orchestrator/signals/format/budget/contract_tests.rs loom/src/orchestrator/signals/budget_contract_tests.rs
rg -n 'CLAUDE_ROUTING|CODEX_ROUTING|BOTH_ROUTING|AGY_ROUTING|(^|[^a-z_])routing_line\(|QUOTA_PRESSURE_PERCENT' loom/src/orchestrator
```

The last command must print nothing (`QUOTA_PRESSURE_PERCENT` remains only in `loom/src/quota/pressure.rs`). It matches the function and its call, and no test name that ends in `routing_line`. Run them in the foreground.

## Traps

- Edit by symbol name and `rg -F` sentinel; the line numbers above are from 3d7d3271f.
- Do not edit the doctrine sentences that name the routing line (`CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`, `README.md`, `skills/loom-plan-writer/references/codex-implementers.md`): stage `doctrine` owns them. List any you find beyond those in your report.
- A test of another module that fails because it expected a `Routing:` line is a premise this stage changed: report its name and assertion; do not edit it.
- The two contract files are edited on purpose (the stage's INTEGRITY list names them); change only what this brief lists.

## Report

Files changed with line counts; the commands above and their results; lines added and deleted outside tests (`budget.rs` only); every sentence outside your files that still describes the routing line, with file and a sentinel.
