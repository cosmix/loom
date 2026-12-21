Read `doc/plans/briefs/native-units-and-admission/common.md`, `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` and `doc/plans/briefs/native-units-and-admission/admission/skeleton-surface.md` first.

# admission / p1-pressure

Lane: codex terra, effort high; common.md rule 13 binds you. About 12 minutes. Wave 1: starts with a1-admission-limit. b1-budget-routing and pl1-placement wait for it.

Every statement about the repository below was read at commit 3d7d3271f, before `PLAN-agy-support` and plans 1 to 3 merged and before the skeleton stages. Read each file of the code map again at the stage base before editing, and anchor every edit by symbol name or by a sentinel phrase found with `rg -F`, never by a line number. If the tree at the stage base contradicts this brief or `common.md`, stop and report; change nothing on your own.

## Goal

Item AD3 of `common.md`. Give `crate::quota::pressure` real bodies: the two private functions of `orchestrator/signals/format/budget.rs`, `fresh` and `under_pressure`, become public functions here, and `used_percent` is new. `under_pressure` is the leading signal of AD3 and takes the user's threshold (`ceilings.shift_percent`, default 75) as an argument. Stage `admission`'s placement and stage `dispatch`'s tick read quota pressure only through this module.

## Files you own

- `loom/src/quota/pressure.rs` (created by the skeleton with stub bodies; you write the bodies)
- `loom/src/quota/pressure_tests.rs` (new)

You edit no other file. `quota/mod.rs` already holds `pub mod pressure;` (skeleton). `budget.rs` is worker b1's; it switches to your functions after you return. A contract file `loom/src/quota/pressure/contract_tests.rs` may exist, declared in `pressure.rs` by `#[cfg(test)] mod contract_tests;`: keep that line and never edit that file.

## Read first

- `loom/src/orchestrator/signals/format/budget.rs`: `QUOTA_PRESSURE_PERCENT` (75.0), `PRESSURE_MIN_SECS_TO_RESET` (1800), `fn fresh` and `fn under_pressure` with the doc comment above `fresh`. Your bodies keep their behaviour exactly, except that the threshold becomes an argument. Read only; do not edit.
- `loom/src/quota/model.rs`: `ProviderQuota { observed_at: i64, windows: Vec<QuotaWindow>, plan, error: Option<String> }`, `QuotaWindow { kind, used_percent: f64, resets_at: Option<i64> }`, `STALE_AFTER_SECS` (600), `FUTURE_SKEW_SECS` (300), `age_secs(observed_at, now)` (a reading stamped more than 300 s ahead of `now` ages as `STALE_AFTER_SECS`). All times are epoch seconds.
- `loom/src/orchestrator/signals/format/budget_tests.rs`: `claude_pressure_depends_on_percent_and_reset_boundaries`, the boundary table you move into your tests.
- `loom/src/quota/mod.rs`: the `#[cfg(test)] mod ..._contract_tests;` pattern and `pub use model::*;` (so `super::ProviderQuota` resolves in `pressure.rs`).

## The change

1. In `pressure.rs` keep the skeleton's module doc, the two constants and the three signatures; restore the parameter names (`provider`, `now`, `threshold_percent`) where the stub prefixed them with `_`.
2. `fresh`: the body of `budget.rs::fresh`, calling `super::age_secs` and `super::STALE_AFTER_SECS`. Move the doc comment of `budget.rs::fresh` with it, worded for this module: a reading counts only when it is recent, error-free and carries at least one window.
3. `under_pressure`: `fresh(provider, now).is_some_and(|p| p.windows.iter().any(...))` with the predicate of `budget.rs::under_pressure`, the constant replaced by the argument: `w.used_percent >= threshold_percent && w.resets_at.is_none_or(|reset| reset.saturating_sub(now) > PRESSURE_MIN_SECS_TO_RESET)`. The `fresh` call is new: `budget.rs` passed an already fresh reading, and the daemon will pass the raw snapshot. Compare the raw percent; no rounding. `QUOTA_PRESSURE_PERCENT` stays as the default of the key; no function of this file reads it.
4. `used_percent`: `fresh(provider, now)` then the maximum `used_percent` over its windows, compared with `f64::total_cmp`; `None` without a fresh reading. A fresh reading has at least one window, so a fresh reading always gives `Some`.
5. Add at the end of `pressure.rs`:

   ```rust
   #[cfg(test)]
   #[path = "pressure_tests.rs"]
   mod tests;
   ```

Every function stays pure: no file access, no clock read. Functions stay under 50 lines; the file stays far under 400.

## Tests to write (`pressure_tests.rs`, module `quota::pressure::tests`)

Use `use super::*;` and `use crate::quota::{ProviderQuota, QuotaWindow, WindowKind, STALE_AFTER_SECS};`, `const NOW: i64 = 1_800_000_000;` and a helper `reading(observed_at, windows: Vec<(f64, Option<i64>)>)` that builds seven-day windows.

- `a_reading_counts_only_when_recent_error_free_and_windowed`: observed at `NOW`, one window: `Some`; observed at `NOW - STALE_AFTER_SECS`: `None`; observed at `NOW - STALE_AFTER_SECS + 1`: `Some`; `error: Some(..)`: `None`; no windows: `None`; `None` input: `None`. Rejects a `<=` staleness bound and a check that ignores `error`.
- `a_reading_stamped_far_ahead_is_stale`: observed at `NOW + 301`: `fresh` is `None`; at `NOW + 300`: `Some`.
- `pressure_depends_on_percent_and_reset_boundaries`: with threshold `QUOTA_PRESSURE_PERCENT`, the table moved from `budget_tests.rs`: (80.0, reset in 172_800 s, true), (80.0, 600, false), (75.0, 1801, true), (74.9, 1801, false), (80.0, 1800, false), (80.0, 1801, true); a window with no `resets_at` at 80%: true; a reset at `NOW` and at `NOW - 1` at 80%: false. Rejects `>` for `>=` on the percent and `>=` for `>` on the reset.
- `pressure_needs_one_pressed_window`: windows (40.0, None) and (80.0, None): true; (40.0, None) and (70.0, None): false.
- `the_threshold_is_the_argument`: a window at 60% with no reset: true at threshold 50.0, true at 60.0, false at 61.0 and at 75.0. Rejects a body that still reads the constant.
- `a_stale_or_failed_reading_is_never_under_pressure`: 95% with no reset, observed `NOW - 900`: false; the same observed at `NOW` with `error`: false. Rejects an `under_pressure` that skips `fresh` (the shape `budget.rs` had).
- `used_percent_is_the_highest_fresh_window`: windows 62.4 and 81.0: `Some(81.0)`; order reversed: `Some(81.0)`.
- `used_percent_is_none_without_a_fresh_reading`: `None`, stale, failed and windowless readings all give `None`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib quota::pressure
rustfmt --edition 2021 --check loom/src/quota/pressure.rs loom/src/quota/pressure_tests.rs
wc -l loom/src/quota/pressure.rs
```

Run them in the foreground.

## Traps

- `budget.rs` still holds its own private `fresh` and `under_pressure` while you work; worker b1 deletes them. Do not touch `budget.rs`.
- Keep `fresh` returning the borrowed reading (`Option<&ProviderQuota>`): b1's `format_model_budget_section` renders from it.
- A crate module named `crate::pressure` exists (the plan pressure-test feature, `loom/src/pressure/`). It is unrelated; write paths as `crate::quota::pressure` or `super::`.

## Report

Files changed with line counts; the commands above and their results; lines added and deleted outside tests; any sentence of a doc comment or knowledge page you saw that your change makes false (expected: none).
